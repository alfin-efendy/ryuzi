//! The /permissions panel and /add-dir, driven through the shell's input step at 120x40
//! (fixtures/settings/permissions-panel-120x40.json, permissions-panel-flows-120x40.json and
//! add-dir-120x40-and-print.json), with Ryuzi's name and project directory (ADR 0001, ADR 0005)
//! and without the Auto mode tab (ADR 0025, ADR 0041).

use super::*;
use crate::application::policy::{Files, NotSaved};
use crate::domain::context::Context;
#[cfg(windows)]
use crate::domain::context::{environment_text, Environment};
use crate::domain::permission::{Kind, Launch, Source, SourceSettings};

const TABS: &str = "  Permissions  Recently blocked   Allow   Ask   Deny   Workspace";
const SEARCH_FOOTER: &str = "  ↓ to navigate · ←/→ to switch · / to search · Esc to close";
const LIST_FOOTER: &str =
    "  ↑/↓ to navigate · ←/→ to switch · / to search · Enter to select · Esc to close";

fn overline() -> String {
    "▔".repeat(WIDTH)
}

/// plugin-panel-offline-120x40.json, without the vendor catalog (ADR 0046).
#[test]
fn plugin_panel_tabs_wrap_and_rows_stay_put() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/plugin");
    for (top, first, end, selected) in [
        (30, 10, 20, None),
        (32, 21, 32, None),
        (14, 33, 43, None),
        (29, 44, 58, Some(35)),
        (30, 59, 67, None),
        (30, 10, 20, None),
    ] {
        let screen = shell.screen();
        assert_eq!(screen[top], overline());
        assert_eq!(screen[39], "  ←/→ to switch · Esc to close");
        assert_eq!(
            shell.inverse(),
            (first..end).map(|x| (top + 1, x)).collect::<Vec<_>>()
        );
        assert_eq!(
            screen.iter().position(|row| row.starts_with("  ❯")),
            selected
        );
        for key in [Key::Up, Key::Down, Key::Enter] {
            shell.key(key);
            assert_eq!(shell.screen(), screen);
        }
        shell.key(Key::Tab);
    }
}

#[test]
fn plugin_panel_has_no_bundled_catalog() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/plugin");
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[37], "");
    shell.key(Key::Tab);
    let body = shell.rows(16, 38);
    assert_eq!(
        body.iter()
            .filter(|row| !row.is_empty())
            .collect::<Vec<_>>(),
        ["  Ryuzi has no built-in plugins."]
    );
}

#[test]
fn plugin_panel_parsed_command_and_completion() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    for line in ["/plugin  ", "/plugins", "/plugins "] {
        shell.enter(line);
        assert!(shell.conversation.modal(), "{line:?}");
        shell.key(Key::Esc);
        assert_eq!(shell.composer.draft().text(), "");
    }
    for c in "/plu".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Tab);
    assert_eq!(shell.composer.draft().text(), "/plugins ");
    shell.key(Key::Enter);
    assert!(shell.conversation.modal());
    shell.key(Key::Esc);
    assert!(shell.enter("/plugin install").is_empty());
    assert!(!shell.conversation.modal());
}

#[test]
fn plugin_panel_arrows_and_back_tab_wrap() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/plugin");
    for (key, column) in [
        (Key::Left, 59),
        (Key::Right, 10),
        (Key::BackTab, 59),
        (Key::BackTab, 44),
        (Key::Right, 59),
        (Key::Tab, 10),
    ] {
        shell.key(key);
        assert_eq!(shell.inverse()[0].1, column);
    }
}

#[test]
fn plugin_panel_fits_both_renderers() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/plugin");
    for label in [
        "Discover",
        "Installed",
        "Built-in",
        "Marketplaces",
        "Errors",
    ] {
        for width in [20, 21, 32, 50, 66, 67, 80, 120] {
            for height in 5..=40 {
                let (_, frame) = shell.frame(None, width, height);
                let rows = frame.panel.as_ref().unwrap();
                assert!(rows.len() <= height);
                assert!(rows.last().unwrap().contains("Esc"));
                let (y, x, n) = frame.panel_inverse.unwrap();
                assert!(x + n <= width);
                assert_eq!(&rows[y][x + 1..x + n - 1], label);
                let classic = view::classic_frame(width, height, &frame);
                assert!(classic[y].contains(&format!("[{label}]")));
                for row in rows.iter().chain(&classic) {
                    assert!(wrap::cells(row) <= width, "{width} {row:?}");
                }
                if height == 5 {
                    assert!(shell
                        .screen_at(width, height)
                        .iter()
                        .any(|r| r.contains(label)));
                }
            }
        }
        shell.key(Key::Tab);
    }
}

#[test]
fn plugin_panel_empty_errors_has_no_selection_or_resolution() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/plugin");
    for _ in 0..4 {
        shell.key(Key::Tab);
    }
    assert_eq!(shell.rows(32, 38), [""; 7]);
    assert_eq!(shell.screen()[39], "  ←/→ to switch · Esc to close");
}

#[test]
fn plugin_panel_records_only_the_command_and_recalls_it() {
    fn snapshot(root: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                entries.extend(snapshot(&path));
                entries.push((path, None));
            } else {
                let bytes = std::fs::read(&path).unwrap();
                entries.push((path, Some(bytes)));
            }
        }
        entries.sort();
        entries
    }

    let (workspace, _) = skill_workspace("plugin-panel");
    let profile = Scratch::new("plugin-profile");
    let journal = Scratch::new("plugin-session");
    let mut boot = Boot::default();
    let provider = anthropic().shared();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
    shell.workspace = workspace.0.clone();
    shell.session_data = Some(profile.0.clone());
    shell
        .conversation
        .open_journal(cleared_journal(&journal), &Default::default());
    let before = (snapshot(&profile.0), snapshot(&workspace.0));
    // plugin-panel-offline-120x40.json, entriesAfterExit: history and the Session line.
    assert_eq!(shell.enter("/plugin"), [Effect::History("/plugin".into())]);
    assert!(shell.conversation.modal());
    for key in [
        Key::Tab,
        Key::Tab,
        Key::Tab,
        Key::Tab,
        Key::Tab,
        Key::Esc,
        Key::Esc,
    ] {
        assert!(shell.key(key).is_empty());
    }
    assert!(!shell.conversation.modal());
    assert_eq!(shell.screen()[6], "❯ /plugin");
    shell.key(Key::Up);
    assert_eq!(shell.composer.draft().text(), "/plugin");
    drop(shell); // Release the Session lock before reopening its journal.
    assert!(matches!(
        kept(&journal.0.join("new.jsonl")).as_slice(),
        [Record::Command { line, result }] if line == "/plugin" && result.is_empty()
    ));
    assert!(provider.requests().is_empty());
    assert_eq!((snapshot(&profile.0), snapshot(&workspace.0)), before);
}

pub(super) const REWIND_ID: &str = "3b9c2f4e-8a1d-4c6b-9e7f-1a2b3c4d5e6f";

fn rewind_path(ws: &Path) -> PathBuf {
    crate::adapters::output::journal::path(ws, ws, REWIND_ID)
}

fn rewind_after_escape(name: &str, mut calls: Vec<Content>, policy: Policy) -> Vec<Content> {
    let scratch = Scratch::new(name);
    let ws = &scratch.0;
    let path = ws.join("notes.txt");
    let mut boot = Boot::default();
    calls.push(write_call("write", path.to_str().unwrap(), "after\n"));
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        vec![calls, text("Done.")],
        policy,
        None,
        Places {
            working: vec![ws.clone()],
            home: None,
        },
        vec![(path.clone(), b"before\n".to_vec())],
    );
    shell.session_data = Some(ws.clone());
    shell.workspace = ws.clone();
    shell.session = REWIND_ID.into();
    let writer = Writer::create(rewind_path(ws), ws, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter("Change it.");
    shell.wait(|s| s.conversation.modal());
    // This pause is specific to file mutations, after dispatch and before the write.
    let (entered, paused) = std::sync::mpsc::channel();
    let (release, resume) = std::sync::mpsc::channel();
    shell.conversation.pause_file(
        release.clone(),
        crate::application::tools::FilePause {
            inside: false,
            entered,
            resume,
        },
    );
    shell.key(Key::Enter);
    paused.recv_timeout(Duration::from_secs(10)).unwrap();
    shell.key(Key::Esc);
    release.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.provider.requests().len(), 1);
    let after = record.file(path.to_str().unwrap()).unwrap();
    assert_eq!(after, "after\n");
    std::fs::write(&path, after).unwrap();
    shell.enter("/rewind");
    for key in [Key::Home, Key::Enter, Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), "before\n");
    drop(shell);
    let (_, records) = Writer::open(rewind_path(ws), ws, Entrypoint::Shell).unwrap();
    let mut history = journal::history(&records);
    let Message::UserBlocks(blocks) = &mut history[2] else {
        panic!("{history:?}")
    };
    // fixtures/sessions/esc-interrupt-resume-120x40.json saves the marker without LF.
    assert_eq!(
        blocks.pop(),
        Some(Content::Text(journal::INTERRUPTED.into()))
    );
    std::mem::take(blocks)
}

#[test]
fn plain_escape_after_rejection_text_keeps_write() {
    let bash = bash_call("bash", "cat rejection.txt", "Print a message");
    let policy = Policy::new(
        &Launch {
            allow: vec![rule("Write")],
            ..Default::default()
        },
        &[(
            Source::User,
            &SourceSettings {
                ask: vec![rule("Bash")],
                ..Default::default()
            },
        )],
        true,
    );
    let results = rewind_after_escape("escape-output", vec![bash], policy);
    assert!(
        matches!(&results[..], [Content::ToolResult(bash), Content::ToolResult(write)]
        if bash == &ToolResult::ran("bash", REJECTION, Some(false))
            && write.tool_use_id == "write" && write.content.contains("updated successfully"))
    );
}

#[test]
fn plain_escape_approved_write_before_dispatch() {
    let path = r"D:\p\ws\notes.txt";
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        vec![vec![write_call("write", path, "after\n")], text("Done.")],
        Policy::default(),
        None,
        read_places(),
        vec![(path.into(), b"before\n".to_vec())],
    );
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    let steps = shell.conversation.hold_steps();
    shell.enter("Change it.");
    // The question is visible but the worker has yet to receive the answer.
    let resume = at_step(&steps, ToolStep::Question);
    drop(steps);
    shell.wait(|s| s.conversation.modal());
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    resume.send(()).unwrap();
    finish_turn(&mut shell);
    assert_eq!(record.file(path).as_deref(), Some("before\n"));
    assert!(journal.changes.lock().unwrap().is_empty());
    assert_eq!(record.provider.requests().len(), 1);

    shell.prompt("next");
    let requests = record.provider.requests();
    let messages = &requests[1].messages;
    assert_eq!(
        messages[2],
        Message::UserBlocks(vec![
            Content::ToolResult(ToolResult::not_run("write", REJECTION)),
            Content::Text(format!("{}\n", journal::INTERRUPTED)),
        ])
    );
    assert_eq!(
        journal::history(&journal.records.lock().unwrap())[..messages.len()],
        saved_tool_interruption(messages)
    );
}

#[test]
fn plain_escape_approved_write_rewinds() {
    let results = rewind_after_escape("escape-write", vec![], Policy::default());
    assert!(matches!(&results[..], [Content::ToolResult(r)]
        if r.tool_use_id == "write" && r.content.contains("updated successfully")));
}

fn select_tool(id: &str, name: &str) -> Vec<Content> {
    vec![tool_call(
        id,
        "ToolSearch",
        serde_json::json!({"query":format!("select:{name}")}),
    )]
}

#[test]
fn tool_search_rewind_keeps_only_surviving_hits_live_and_reopened() {
    let scratch = Scratch::new("search-rewind");
    let ws = &scratch.0;
    let mut boot = Boot::default();
    let (mut shell, record) = rewind_turns(
        &mut boot,
        &scratch,
        0,
        vec![
            select_tool("a", "WebFetch"),
            text("First."),
            select_tool("b", "NotebookEdit"),
            text("Second."),
            text("After."),
        ],
    );
    shell.prompt("Find fetch.");
    shell.prompt("Find notebooks.");
    let loaded = |record: &ToolRecord| {
        record
            .provider
            .requests()
            .last()
            .unwrap()
            .tools
            .iter()
            .map(|t| t.name)
            .filter(|name| matches!(*name, "WebFetch" | "NotebookEdit"))
            .collect::<Vec<_>>()
    };
    assert_eq!(loaded(&record), ["NotebookEdit", "WebFetch"]);
    shell.enter("/rewind");
    for key in [Key::Up, Key::Enter, Key::Char('1')] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "Find notebooks.");
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    shell.prompt("New branch.");
    let live = loaded(&record);
    drop(shell);
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Resumed.")], allow_bash(), None);
    let (writer, kept) = Writer::open(rewind_path(ws), ws, Entrypoint::Shell).unwrap();
    let reopened = journal::reopen(kept);
    shell.transcript = shell
        .conversation
        .open_journal(Recorder::reopened(Box::new(writer), &reopened), &reopened);
    shell.prompt("Continue.");
    assert_eq!(loaded(&record), ["WebFetch"]);
    assert_eq!(live, ["WebFetch"]);
}

/// fixtures/context/tool-search-persistence-120x40.json. Repeated calls count once.
#[test]
fn tool_search_compact_lists_calls_in_order() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![
            select_tool("a", "NotebookEdit"),
            select_tool("b", "WebFetch"),
            vec![tool_call("c", "NotebookEdit", serde_json::json!({}))],
            text("Done."),
            text("<summary>Found tools.</summary>"),
            text("After."),
            text("<summary>Still here.</summary>"),
            text("Second."),
        ],
        Policy::default(),
        None,
    );
    shell.prompt("Find tools.");
    for prompt in ["Next.", "Again."] {
        shell.prompt("/compact");
        shell.prompt(prompt);
        let requests = record.provider.requests();
        let Message::Summary(summary) = &requests.last().unwrap().messages[0] else {
            panic!()
        };
        assert!(
            summary.contains(
                "<tools-used-before-summary>NotebookEdit, ToolSearch</tools-used-before-summary>"
            ),
            "{summary}"
        );
    }
}

/// fixtures/context/tool-search-120x40.json, project local ask rule.
#[test]
fn tool_search_rule_dialog_and_remember_choice() {
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.add(Kind::Ask, rule("ToolSearch"), Source::Local);
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![select_tool("s", "NotebookEdit"), text("Done.")],
        policy,
        None,
    );
    shell.enter("Find notebooks.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    let screen = shell.screen();
    for row in [
        " Tool use",
        " │ Fetches full schema definitions for deferred tools so they can be called.",
        " │ Deferred tools appear by name in <system-reminder> messages. Until fetched, only the name is known — there is no…",
        " (ctrl+o to expand description)",
        " ToolSearch",
        " Rule ToolSearch from project local settings says to ask.",
        " /permissions to update rules",
        " Do you want to proceed?",
        " ❯ 1. Yes",
        &format!("   2. Yes, and don't ask again for ToolSearch commands in {}",fixture_path!("ws")),
        "   3. No",
        " Esc to cancel · Tab to amend",
    ] {
        assert!(screen.iter().any(|line| line == row), "{row:?} in {screen:#?}");
    }
    shell.key(Key::CtrlO);
    assert!(shell
        .screen()
        .iter()
        .any(|line| line.contains("collapse description")));
    shell.key(Key::CtrlO);
    shell.key(Key::Char('2'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(*record.rules.lock().unwrap(), ["ToolSearch"]);
    assert!(record.provider.requests()[1]
        .tools
        .iter()
        .any(|t| t.name == "NotebookEdit"));
}

/// Run the picker fixture's prompts, mirroring the in-memory tools to disk between turns.
pub(super) fn rewind_shell<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    count: usize,
) -> (Shell<'a>, ToolRecord) {
    rewind_turns(boot, scratch, count, vec![])
}

pub(super) fn rewind_turns<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    count: usize,
    extra: Vec<Vec<Content>>,
) -> (Shell<'a>, ToolRecord) {
    let ws = &scratch.0;
    let notes = ws.join("notes.txt");
    let new = ws.join("new.txt");
    let policy = Policy::new(
        &Launch {
            allow: vec![rule("Edit"), rule("Write"), rule("Bash")],
            ..Default::default()
        },
        &[],
        true,
    );
    let mut turns = vec![
        text("Alpha reply."),
        vec![edit_call(
            "toolu_p26_0002",
            notes.to_str().unwrap(),
            "line two",
            "line 2 edited",
            None,
        )],
        text("Bravo reply."),
        vec![write_call(
            "toolu_p26_0004",
            new.to_str().unwrap(),
            "new file line 1\nnew file line 2\n",
        )],
        text("Charlie reply."),
        text("Delta reply."),
    ];
    turns.truncate([0, 1, 3, 5, 6][count]);
    turns.extend(extra);
    let (mut shell, record) = tool_shell_in(
        boot,
        turns,
        policy,
        None,
        Places {
            working: vec![ws.clone()],
            home: None,
        },
        vec![(notes, b"line one\nline two\nline three\n".to_vec())],
    );
    shell.session_data = Some(ws.clone());
    shell.workspace = ws.clone();
    shell.session = REWIND_ID.into();
    let writer = Writer::create(rewind_path(ws), ws, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    for line in [
        "Alpha topic.",
        "Edit the notes.",
        "Write a new file.",
        "Delta topic.",
    ]
    .into_iter()
    .take(count)
    {
        shell.prompt(line);
        for (path, bytes) in record.files.lock().unwrap().iter() {
            std::fs::write(path, bytes).unwrap();
        }
    }
    (shell, record)
}

fn rewind_rows(shell: &Shell, fixture: &str, step: usize, first: usize) {
    rewind_launch_rows(shell, fixture, 0, step, first);
}

fn rewind_launch_rows(shell: &Shell, fixture: &str, launch: usize, step: usize, first: usize) {
    let fixture: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let screen = shell.screen();
    for (key, expected) in fixture["launches"][launch]["steps"][step]["rows"]
        .as_object()
        .unwrap()
    {
        let Ok(row) = key.parse::<usize>() else {
            continue;
        };
        if row >= first {
            let expected = expected
                .as_str()
                .unwrap()
                .replace("{S1}", REWIND_ID)
                .replace("{topRuleFullWidth}", &overline());
            if expected.contains("{age}") {
                assert!(screen[row].starts_with("  │ (") && screen[row].ends_with(" ago)"));
            } else {
                assert_eq!(screen[row], expected, "row {row}: {screen:#?}");
            }
        }
    }
}

const PICKER: &str = include_str!(
    "../../../../../../../tests/fixtures/sessions/rewind-picker-open-cancel-120x40.json"
);
const EDGES: &str =
    include_str!("../../../../../../../tests/fixtures/sessions/rewind-edges-120x40.json");

/// Replay the files-only restore with four follow-ups since entering plan mode.
/// chunk-apeq4vjx.js, zXo counts the fifth prompt on the next pass.
#[test]
fn plan_reminder_after_files_only_rewind() {
    use crate::application::tools::plan::is_reminder;

    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/sessions/rewind-files-120x40.json"
    ))
    .unwrap();
    let steps = &fixture["launches"][0]["steps"];
    let scratch = Scratch::new("plan-rewind");
    let mut boot = Boot::default();
    let notes = scratch.0.join("notes.txt");
    let mut replies = vec![vec![read_call("read", notes.to_str().unwrap())]];
    replies.extend(vec![text("Done."); 7]);
    let (mut shell, record) = rewind_turns(&mut boot, &scratch, 2, replies);
    shell.key(Key::BackTab);
    shell.key(Key::BackTab);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    shell.prompt("Plan the marker.");
    for i in 1..=4 {
        shell.prompt(&format!("Follow-up {i}"));
    }
    let before = record.provider.requests();
    assert!(before[3].messages.last().is_some_and(is_reminder));
    shell.enter(steps[2]["input"]["text"].as_str().unwrap());
    // Select "Edit the notes." despite the extra planning turns.
    for key in [
        Key::Home,
        Key::Down,
        Key::Enter,
        Key::Down,
        Key::Down,
        Key::Enter,
    ] {
        shell.key(key);
    }
    assert_eq!(
        std::fs::read_to_string(&notes).unwrap(),
        "line one\nline two\nline three\n"
    );
    let prompt = steps[5]["input"]["text"].as_str().unwrap();
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    shell.prompt(prompt);
    shell.prompt("Continue.");
    let requests = record.provider.requests();
    let fifth = &requests[requests.len() - 2].messages;
    let sixth = &requests.last().unwrap().messages;
    assert!(fifth.starts_with(&before.last().unwrap().messages));
    assert_eq!(fifth.iter().filter(|m| is_reminder(m)).count(), 1);
    let request = steps[5]["requests"][1].as_str().unwrap();
    let (_, note) = request.split_once("starts '").unwrap();
    let (prefix, _) = note.split_once("'. Nothing").unwrap();
    let prefix = prefix
        .replace('\\', std::path::MAIN_SEPARATOR_STR)
        .replace("{workspace}", &scratch.0.display().to_string());
    assert!(matches!(&fifth[fifth.len() - 2..],
        [Message::User(line), Message::System(note)] if line == prompt && note.starts_with(&prefix)));
    assert!(sixth.last().is_some_and(is_reminder));
    assert_eq!(sixth.iter().filter(|m| is_reminder(m)).count(), 2);
}

/// rewind-files-120x40.json, files and filesbash. Mirror the shell's append on disk.
#[test]
fn rewind_files_keeps_the_transcript_and_reports_only_the_rewritten_file() {
    const FILES: &str =
        include_str!("../../../../../../../tests/fixtures/sessions/rewind-files-120x40.json");
    for (case, count, prompt, command) in [
        (0, 3, "Append to the log.", "echo x >> log.txt"),
        (1, 2, "Append to the notes.", "echo y >> notes.txt"),
    ] {
        let scratch = Scratch::new("rewind-files");
        let ws = &scratch.0;
        let mut boot = Boot::default();
        let (mut shell, record) = rewind_turns(
            &mut boot,
            &scratch,
            count,
            vec![
                vec![bash_call("append", command, "Append")],
                text("Done."),
                text("Next."),
            ],
        );
        shell.prompt(prompt);
        let notes = ws.join("notes.txt");
        let extra = if case == 0 { "user line" } else { "y" };
        std::fs::write(
            &notes,
            format!("line one\nline 2 edited\nline three\n{extra}\n"),
        )
        .unwrap();
        std::fs::write(ws.join("log.txt"), "log start\nx\n").unwrap();
        std::fs::write(ws.join("user.txt"), "user changed\n").unwrap();
        let before = shell.screen();
        let journal = || std::fs::read(rewind_path(ws)).unwrap();
        let bytes = journal();
        shell.enter("/rewind");
        rewind_launch_rows(&shell, FILES, case, [2, 1][case], 18);
        shell.key(Key::Home);
        shell.key(Key::Down);
        for key in [Key::Enter, Key::Down, Key::Down] {
            shell.key(key);
        }
        rewind_launch_rows(&shell, FILES, case, 3, 20);
        shell.key(Key::Enter);
        assert_eq!(
            std::fs::read_to_string(&notes).unwrap(),
            "line one\nline two\nline three\n"
        );
        assert!(!ws.join("new.txt").exists());
        assert_eq!(
            std::fs::read_to_string(ws.join("log.txt")).unwrap(),
            "log start\nx\n"
        );
        assert_eq!(
            std::fs::read_to_string(ws.join("user.txt")).unwrap(),
            "user changed\n"
        );
        assert_eq!(shell.screen(), before);
        assert_eq!(journal(), bytes);
        shell.prompt("After restore.");
        let requests = record.provider.requests();
        let messages = &requests.last().unwrap().messages;
        let prior = &requests[requests.len() - 2].messages;
        assert_eq!(messages[..prior.len()], prior[..]);
        assert_eq!(
            messages[messages.len() - 2],
            Message::User("After restore.".into())
        );
        assert!(
            matches!(messages.last(), Some(Message::System(note)) if note.starts_with(
            &format!("Note: {} changed on disk since you last read it.", notes.display())
        ) && !note.contains("new.txt"))
        );
        shell.enter("/rewind");
        if case == 0 {
            rewind_rows(&shell, FILES, 6, 20);
        } else {
            assert_eq!(shell.screen()[30], "    notes.txt +1 -1");
        }
    }
}

/// Exact notes from files and filesbash, run 1. In filesbash the four-line
/// version was reported after Bash, so use that version as the restore target.
#[test]
fn rewind_disk_notes_number_the_restored_lines() {
    for (target, current, expected) in [
        (
            "line one\nline two\nline three\n",
            "line one\nline 2 edited\nline three\nuser line\n",
            "1\tline one\n2\tline two\n3\tline three",
        ),
        (
            "line one\nline 2 edited\nline three\ny\n",
            "line one\nline 2 edited\nline three\n",
            "1\tline one\n2\tline 2 edited\n3\tline three\n4\ty",
        ),
        (
            "extra\na\nb\nc\nd\ne\nf\ng\nh\ni\nj\nend\n",
            "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nold\n",
            "1\textra\n2\ta\n3\tb\n4\tc\n...\n9\th\n10\ti\n11\tj\n12\tend",
        ),
    ] {
        let scratch = Scratch::new("rewind-note");
        let mut boot = Boot::default();
        let (mut shell, record) = rewind_turns(
            &mut boot,
            &scratch,
            2,
            vec![text("Charlie reply."), text("Delta reply.")],
        );
        let notes = scratch.0.join("notes.txt");
        std::fs::write(&notes, target).unwrap();
        shell.prompt("Checkpoint.");
        std::fs::write(&notes, current).unwrap();
        shell.enter("/rewind");
        for key in [Key::Up, Key::Enter, Key::Char('3')] {
            shell.key(key);
        }
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), target);
        shell.prompt("After restore.");
        let requests = record.provider.requests();
        assert_eq!(
            requests.last().unwrap().messages.last(),
            Some(&Message::System(format!(
                "Note: {} changed on disk since you last read it. That's usually deliberate, \
                 so take it as the current state rather than reverting it; if the change looks \
                 wrong, say so rather than undoing it yourself — otherwise no need to call it \
                 out. Here are the relevant changes (shown with line numbers):\n{expected}",
                notes.display()
            )))
        );
    }
}

#[test]
fn rewind_recorded_edit_resolves_the_relative_path() {
    let scratch = Scratch::new("rewind-relative");
    let mut boot = Boot::default();
    drop(rewind_shell(&mut boot, &scratch, 2));
    let ws = &scratch.0;
    let elsewhere = ws.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let (writer, kept) = Writer::open(rewind_path(ws), &elsewhere, Entrypoint::Shell).unwrap();
    let recorder = Recorder::reopened(Box::new(writer), &journal::reopen(kept));
    let Content::ToolUse(call) = edit_call("edit", "dir/../notes.txt", "two", "2", None) else {
        unreachable!()
    };
    let (path, before) = recorder.file_before(1, &call).unwrap();
    let change = crate::application::tools::Change::recorded(&call, path, before).unwrap();
    assert_eq!(change.path, ws.join("notes.txt"));
    assert_eq!(change.after, b"line one\nline 2\nline three\n");
}

#[test]
fn rewind_recorded_edit_requires_replace_all_for_multiple_matches() {
    use crate::application::tools::Change;
    for all in [Some(true), Some(false), None] {
        let Content::ToolUse(call) = edit_call("edit", "notes.txt", "a", "b", all) else {
            unreachable!()
        };
        let change = Change::recorded(&call, "notes.txt".into(), Some(b"a a".to_vec()));
        if all == Some(true) {
            assert_eq!(change.unwrap().after, b"b b");
        } else {
            assert!(change.is_none());
        }
    }
}

#[test]
fn rewind_both_reports_restored_files_when_the_journal_cannot_supply_history() {
    let scratch = Scratch::new("rewind-no-history");
    let ws = &scratch.0;
    let mut boot = Boot::default();
    drop(rewind_shell(&mut boot, &scratch, 3));
    let (mut shell, _) = tool_shell(&mut boot, vec![], allow_bash(), None);
    let (writer, kept) = Writer::open(rewind_path(ws), ws, Entrypoint::Shell).unwrap();
    let reopened = journal::reopen(kept);
    shell.transcript = shell
        .conversation
        .open_journal(Recorder::reopened(Box::new(writer), &reopened), &reopened);
    let before = shell.screen();
    shell.enter("/rewind");
    for key in [Key::Up, Key::Up, Key::Enter] {
        shell.key(key);
    }
    std::fs::write(rewind_path(ws), "").unwrap();
    shell.key(Key::Enter);
    assert!(!ws.join("new.txt").exists());
    assert_eq!(
        std::fs::read_to_string(ws.join("notes.txt")).unwrap(),
        "line one\nline two\nline three\n"
    );
    let failed = shell.screen();
    assert!(failed
        .iter()
        .any(|row| row.contains("Failed to restore the conversation")));
    assert!(failed
        .iter()
        .any(|row| row.contains("The code was restored.")));
    assert!(!failed
        .iter()
        .any(|row| row.contains("Restore code and conversation")));
    shell.key(Key::Enter);
    assert_eq!(shell.screen(), failed);
    shell.key(Key::Esc);
    assert_eq!(shell.screen(), before);
}

/// rewind-both-120x40.json. The branch has no disk-change note from its discarded turns.
#[test]
fn rewind_both_restores_files_and_the_prompt() {
    const BOTH: &str =
        include_str!("../../../../../../../tests/fixtures/sessions/rewind-both-120x40.json");
    let scratch = Scratch::new("rewind-both");
    let mut boot = Boot::default();
    let (mut shell, record) = rewind_turns(&mut boot, &scratch, 3, vec![text("Echo reply.")]);
    let journal = || std::fs::read(rewind_path(&scratch.0)).unwrap();
    let before = journal();
    shell.enter("/rewind");
    shell.key(Key::Up);
    shell.key(Key::Up);
    rewind_rows(&shell, BOTH, 1, 21);
    shell.key(Key::Enter);
    rewind_rows(&shell, BOTH, 2, 20);
    shell.key(Key::Enter);
    assert_eq!(shell.composer.draft().text(), "Edit the notes.");
    assert_eq!(
        std::fs::read_to_string(scratch.0.join("notes.txt")).unwrap(),
        "line one\nline two\nline three\n"
    );
    assert!(!scratch.0.join("new.txt").exists());
    assert_eq!(journal(), before);
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    shell.prompt("After restore.");
    let requests = record.provider.requests();
    assert_eq!(
        requests[5].messages,
        requests[1]
            .messages
            .iter()
            .take(2)
            .cloned()
            .chain([Message::User("After restore.".into())])
            .collect::<Vec<_>>()
    );
    shell.enter("/rewind");
    rewind_rows(&shell, BOTH, 5, 24);
}

/// rewind-edges-120x40.json, missing, readonly, nobackup and nobackupboth.
fn rewind_edge(case: usize) {
    use std::fs;
    let scratch = Scratch::new(&format!("rewind-edges-{case}"));
    let ws = &scratch.0;
    let mut boot = Boot::default();
    let (mut shell, record) = rewind_shell(&mut boot, &scratch, 3);
    let notes = ws.join("notes.txt");
    let new = ws.join("new.txt");
    let original = fs::metadata(&notes).unwrap().permissions();
    match case {
        4 => fs::remove_file(&notes).unwrap(),
        5 => {
            let mut locked = original.clone();
            locked.set_readonly(true);
            fs::set_permissions(&notes, locked).unwrap();
        }
        _ => {
            for copy in fs::read_dir(ws.join("file-history").join(REWIND_ID)).unwrap() {
                fs::remove_file(copy.unwrap().path()).unwrap();
            }
        }
    }
    let journal = || fs::read(rewind_path(ws)).unwrap();
    let before = journal();
    shell.enter("/rewind");
    if matches!(case, 4 | 6) {
        rewind_launch_rows(&shell, EDGES, case, 1, 26);
    }
    for key in [Key::Up, Key::Up, Key::Enter] {
        shell.key(key);
    }
    if matches!(case, 5 | 6) {
        rewind_launch_rows(&shell, EDGES, case, if case == 5 { 1 } else { 2 }, 25);
    }
    if case != 7 {
        shell.key(Key::Down);
        shell.key(Key::Down);
    }
    if case == 4 {
        rewind_launch_rows(&shell, EDGES, case, 2, 25);
    }
    shell.key(Key::Enter);
    if case == 5 {
        assert!(fs::metadata(&notes).unwrap().permissions().readonly());
        fs::set_permissions(&notes, original).unwrap();
    }
    assert_eq!(record.provider.requests().len(), 5);
    assert_eq!(journal(), before);
    if case == 4 {
        assert_eq!(
            fs::read_to_string(&notes).unwrap(),
            "line one\nline two\nline three\n"
        );
        assert!(!new.exists());
        assert!(shell.screen().iter().any(|r| r.contains("Charlie reply.")));
        return;
    }
    assert_eq!(
        fs::read_to_string(&notes).unwrap(),
        "line one\nline 2 edited\nline three\n"
    );
    assert_eq!(
        fs::read_to_string(&new).unwrap(),
        "new file line 1\nnew file line 2\n"
    );
    let step = [2, 3, 0][case - 5];
    rewind_launch_rows(&shell, EDGES, case, step, 33);
    shell.key(Key::Enter);
    rewind_launch_rows(&shell, EDGES, case, step, 33);
    shell.key(Key::Esc);
    assert!(!shell
        .screen()
        .iter()
        .any(|r| r.contains("Failed to restore")));
    assert_eq!(
        shell.screen().iter().any(|r| r.contains("Charlie reply.")),
        case != 7
    );
    assert_eq!(
        shell.composer.draft().text(),
        if case == 7 { "Edit the notes." } else { "" }
    );
}

#[test]
fn rewind_edge_missing() {
    rewind_edge(4);
}
#[test]
fn rewind_edge_readonly() {
    rewind_edge(5);
}
#[test]
fn rewind_edge_nobackup() {
    rewind_edge(6);
}
#[test]
fn rewind_edge_nobackupboth() {
    rewind_edge(7);
}

/// rewind-reopen-120x40.json, conv and both, launches 2 and 3.
#[test]
fn rewind_reopen_offers_only_the_surviving_chain() {
    const REOPEN: &str =
        include_str!("../../../../../../../tests/fixtures/sessions/rewind-reopen-120x40.json");
    for (first, up, choice) in [(0, 1, '2'), (2, 2, '1')] {
        let scratch = Scratch::new("rewind-reopen");
        let ws = &scratch.0;
        let mut boot = Boot::default();
        let (mut shell, _) = rewind_turns(&mut boot, &scratch, 3, vec![text("Echo reply.")]);
        shell.enter("/rewind");
        for _ in 0..up {
            shell.key(Key::Up);
        }
        for key in [Key::Enter, Key::Char(choice), Key::Esc, Key::Esc] {
            shell.key(key);
        }
        shell.prompt("After restore.");
        drop(shell);
        for launch in first..first + 2 {
            let (mut shell, record) =
                tool_shell(&mut boot, vec![text("Foxtrot reply.")], allow_bash(), None);
            let (writer, kept) = Writer::open(rewind_path(ws), ws, Entrypoint::Shell).unwrap();
            let reopened = journal::reopen(kept);
            shell.transcript = shell
                .conversation
                .open_journal(Recorder::reopened(Box::new(writer), &reopened), &reopened);
            assert!(!shell.screen().iter().any(|r| r.contains("Charlie reply.")));
            shell.enter("/rewind");
            rewind_launch_rows(&shell, REOPEN, launch, usize::from(launch != 3), 21);
            if launch == first {
                shell.key(Key::Home);
                shell.key(Key::Enter);
                rewind_launch_rows(&shell, REOPEN, launch, 2, 20);
                shell.key(Key::Esc);
            }
            shell.key(Key::Esc);
            shell.prompt(if launch == first {
                "After resume."
            } else {
                "After continue."
            });
            let requests = record.provider.requests();
            assert_eq!(
                requests[0].messages[..reopened.history.len()],
                reopened.history
            );
        }
    }
}

#[test]
fn resume_guard_on_rewind() {
    let scratch = Scratch::new("rewind-busy");
    let mut boot = Boot::default();
    let mut call = bash_call("task", "sleep 20", "Wait");
    if let Content::ToolUse(tool) = &mut call {
        tool.input.insert("run_in_background".into(), true.into());
    }
    let turns = vec![vec![call], text("Started."), text("Notified.")];
    let (mut shell, record) = rewind_turns(&mut boot, &scratch, 1, turns);
    let previous = std::fs::read(rewind_path(&scratch.0)).unwrap();
    assert!(shell.clear("/clear".into()));
    let current = shell.session.clone();
    shell.prompt("Start it.");
    assert_eq!(record.ran(), ["sleep 20"]);
    shell.enter("/rewind");
    shell.key(Key::Home);
    shell.key(Key::Enter);
    assert_eq!(shell.session, current);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/rewind", WAIT_FOR_OPERATION))
    );
    record.end_task(TASK, 0);
    shell.tick(Instant::now());
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.provider.requests().len(), 4);
    assert_eq!(std::fs::read(rewind_path(&scratch.0)).unwrap(), previous);
}

/// rewind-edges-120x40.json, clear and clearrestore.
#[test]
fn rewind_clear_reopens_the_previous_session_or_restores_within_the_new_one() {
    for resume in [true, false] {
        let scratch = Scratch::new("rewind-clear");
        let mut boot = Boot::default();
        let (mut shell, record) = rewind_turns(
            &mut boot,
            &scratch,
            2,
            vec![text("Charlie reply."), text("Delta reply.")],
        );
        let previous = std::fs::read(rewind_path(&scratch.0)).unwrap();
        let effects = shell.enter("/clear");
        let line = effects
            .into_iter()
            .find_map(|effect| match effect {
                Effect::Clear(line) => Some(line),
                _ => None,
            })
            .unwrap();
        assert!(shell.clear(line));
        let current = shell.session.clone();
        assert_ne!(current, REWIND_ID);
        shell.prompt("Charlie topic.");
        shell.enter("/rewind");
        rewind_launch_rows(&shell, EDGES, 1, 1, 21);
        for key in [Key::Up, Key::Up, Key::Enter] {
            shell.key(key);
        }
        rewind_launch_rows(&shell, EDGES, 1, 2, 30);
        if resume {
            shell.key(Key::Esc);
            shell.key(Key::Home);
            approve_previous(&mut shell);
            assert_eq!(shell.session, REWIND_ID);
            let fixture: serde_json::Value = serde_json::from_str(EDGES).unwrap();
            let expected = &fixture["launches"][1]["steps"][3]["rows"];
            for row in ["18", "19"] {
                assert!(
                    shell
                        .screen()
                        .iter()
                        .any(|r| r.replace('\u{a0}', " ") == expected[row].as_str().unwrap()),
                    "{row}"
                );
            }
            assert!(shell.screen().iter().any(|r| r.contains("Bravo reply.")));
            assert!(!shell.screen().iter().any(|r| r.contains("Charlie reply.")));
            assert!(shell.composer.draft().is_empty());
            shell.enter("/rewind");
            rewind_launch_rows(&shell, EDGES, 1, 4, 29);
        } else {
            shell.key(Key::Enter);
            assert_eq!(shell.session, current);
            assert!(shell.transcript.is_empty());
            assert_eq!(shell.composer.draft().text(), "/clear ");
            assert_eq!(shell.composer.hint().as_deref(), Some("[name]"));
            for _ in 0..10 {
                shell.key(Key::Backspace);
            }
            shell.enter("/rewind");
            rewind_launch_rows(&shell, EDGES, 2, 1, 27);
            shell.key(Key::Esc);
            shell.prompt("After restore.");
            assert_eq!(
                record.provider.requests().last().unwrap().messages,
                [Message::User("After restore.".into())]
            );
            shell.enter("/rewind");
            rewind_launch_rows(&shell, EDGES, 2, 3, 29);
        }
        assert_eq!(std::fs::read(rewind_path(&scratch.0)).unwrap(), previous);
        assert_eq!(record.provider.requests().len(), if resume { 4 } else { 5 });
    }
}

/// rewind-edges-120x40.json, compact. A restore sends the original turn again.
#[test]
fn rewind_compact_restores_the_original_messages() {
    let scratch = Scratch::new("rewind-compact");
    let mut boot = Boot::default();
    let (mut shell, record) = rewind_turns(
        &mut boot,
        &scratch,
        2,
        vec![
            text("<summary>The user asked for an edit of notes.txt, and it was made.</summary>"),
            text("Charlie reply."),
            text("Delta reply."),
        ],
    );
    shell.prompt("/compact");
    shell.prompt("Charlie topic.");
    assert!(matches!(
        record.provider.requests().last().unwrap().messages.first(),
        Some(Message::Summary(_))
    ));
    let before = std::fs::read(rewind_path(&scratch.0)).unwrap();
    shell.enter("/rewind");
    rewind_launch_rows(&shell, EDGES, 3, 1, 18);
    shell.key(Key::Home);
    shell.key(Key::Enter);
    rewind_launch_rows(&shell, EDGES, 3, 2, 25);
    for key in [Key::Esc, Key::Down, Key::Enter, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "Edit the notes.");
    assert!(!shell
        .screen()
        .iter()
        .any(|r| r.contains("Compacted") || r.contains("Charlie reply.")));
    assert_eq!(std::fs::read(rewind_path(&scratch.0)).unwrap(), before);
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    shell.prompt("After restore.");
    let requests = record.provider.requests();
    let messages = &requests.last().unwrap().messages;
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0], Message::User("Alpha topic.".into()));
    assert!(
        matches!(&messages[1], Message::AssistantBlocks(blocks) if blocks == &text("Alpha reply."))
    );
    assert_eq!(messages[2], Message::User("After restore.".into()));
    shell.enter("/rewind");
    rewind_launch_rows(&shell, EDGES, 3, 5, 29);
}

/// compact-classic-120x40.json, classic-instructions: the classic renderer's screen starts at
/// the compaction, so /rewind offers the `/compact` command and what came after it, and restoring
/// that command keeps the summary.
#[test]
fn classic_rewind_restores_the_compact_command_with_its_summary() {
    for later in [true, false] {
        let scratch = Scratch::new("rewind-compact-classic");
        let mut boot = Boot::default();
        let (mut shell, record) = rewind_turns(
            &mut boot,
            &scratch,
            2,
            vec![
                text(
                    "<summary>The user asked for an edit of notes.txt, and it was made.</summary>",
                ),
                text("Charlie reply."),
                text("Delta reply."),
            ],
        );
        shell.composer.set_renderer(Renderer::Classic);
        shell.prompt("/compact");
        if later {
            shell.prompt("Charlie topic.");
        }
        let before = std::fs::read(rewind_path(&scratch.0)).unwrap();
        let banner = "∷ Conversation compacted (ctrl+o for the summary)";
        shell.enter("/rewind");
        let screen = shell.screen();
        assert!(
            !screen
                .iter()
                .any(|r| r.contains("Alpha topic.") || r.contains("Edit the notes.")),
            "{screen:#?}"
        );
        shell.key(Key::Home);
        assert!(shell.screen().iter().any(|r| r == "  ❯ /compact"));
        shell.key(Key::Enter);
        shell.key(Key::Enter);
        assert_eq!(shell.composer.draft().text().trim_end(), "/compact");
        let screen = shell.screen();
        assert!(
            screen.iter().any(|r| r == banner) && screen.iter().any(|r| r == "● Bravo reply."),
            "{screen:#?}"
        );
        assert!(
            !screen
                .iter()
                .any(|r| r.contains("Compacted (") || r.contains("Charlie")),
            "{screen:#?}"
        );
        assert_eq!(std::fs::read(rewind_path(&scratch.0)).unwrap(), before);
        shell.key(Key::Esc);
        shell.key(Key::Esc);
        shell.prompt("After restore.");
        let requests = record.provider.requests();
        let messages = &requests.last().unwrap().messages;
        assert_eq!(messages.len(), 3, "{later}: {messages:#?}");
        assert!(matches!(&messages[0], Message::Summary(s) if s.contains("notes.txt")));
        assert!(
            matches!(&messages[1], Message::AssistantBlocks(blocks) if blocks == &text("Bravo reply."))
        );
        assert_eq!(messages[2], Message::User("After restore.".into()));
    }
}

/// A Session without a journal has no saved file: the classic renderer draws the banner alone,
/// and a second compaction leaves one.
#[test]
fn classic_compaction_without_a_journal_draws_the_banner_alone() {
    let mut boot = Boot::default();
    let summary = "<summary>Condensed.</summary>";
    let (mut shell, _) = tool_shell_in(
        &mut boot,
        ["One.", summary, "Two.", summary].map(text).into(),
        allow_bash(),
        None,
        Places {
            working: vec![],
            home: None,
        },
        vec![],
    );
    shell.composer.set_renderer(Renderer::Classic);
    for line in ["First.", "/compact", "Second.", "/compact"] {
        shell.prompt(line);
    }
    let screen = shell.screen();
    let banners = screen
        .iter()
        .filter(|r| *r == "∷ Conversation compacted (ctrl+o for the summary)");
    assert_eq!(banners.count(), 1, "{screen:#?}");
    assert!(
        !screen
            .iter()
            .any(|r| r.contains("Earlier messages are saved in") || r.contains("First.")),
        "{screen:#?}"
    );
    assert!(screen.iter().any(|r| r == "● Two."), "{screen:#?}");
}

/// A prompt that a rewind summary covered has no row left. The classic renderer's screen starts
/// at a later compaction, so /rewind offers that prompt no more.
#[test]
fn classic_compaction_drops_a_prompt_that_a_summary_covered() {
    let scratch = Scratch::new("compact-covered");
    let mut boot = Boot::default();
    let turns = [text("One"), text("Two"), text(SUMMARY), text(SUMMARY)];
    let path = rewind_path(&scratch.0);
    let (mut shell, _) = journal_shell(&mut boot, turns.into(), allow_bash(), None, &path);
    shell.composer.set_renderer(Renderer::Classic);
    shell.prompt("Alpha");
    shell.prompt("Bravo");
    summary_at(&mut shell, 1, false);
    shell.key(Key::CtrlU);
    shell.prompt("/compact");
    shell.enter("/rewind");
    let screen = shell.screen();
    assert!(screen.iter().any(|r| r == "    /compact"), "{screen:#?}");
    assert!(!screen.iter().any(|r| r.contains("Bravo")), "{screen:#?}");
}

/// compact-classic-120x40.json, classic-interrupted: the last message of the Model stays with
/// what follows it. Its words come before its calls.
#[test]
fn classic_compaction_keeps_the_last_message_of_an_interrupted_turn() {
    let call = || read_call("read", "notes.txt");
    let answer = || {
        let result = ToolResult::ran("read", "notes", None);
        Message::UserBlocks(vec![Content::ToolResult(result)])
    };
    let row = |text: &str| Entry::Row(text.into());
    let entries = [
        row("First"),
        Entry::reply("One".into()),
        row("Second"),
        Entry::reply("I look.".into()),
        Entry::SuccessfulCall(vec!["Read".into()]),
        row("Interrupted"),
    ];
    let start = |last: Vec<Content>, earlier: bool| {
        let mut history = vec![user("First"), Message::AssistantBlocks(text("One"))];
        history.truncate(if earlier { 2 } else { 1 });
        history.extend([Message::AssistantBlocks(last), answer()]);
        rewind::kept_from(&entries, journal::shown_reply(&history)).0
    };
    assert_eq!(start(vec![call()], true), 4);
    assert_eq!(start([text("I look."), vec![call()]].concat(), true), 3);
    // The Model said nothing before it: the reference keeps nothing.
    assert_eq!(start(vec![call()], false), entries.len());
    // A reply of thinking alone draws no entry, so no older one stands for it.
    let silent = [user("First"), Message::AssistantBlocks(text("One"))];
    let silent = [&silent[..], &[Message::AssistantBlocks(vec![])]].concat();
    let (start, _) = rewind::kept_from(&entries, journal::shown_reply(&silent));
    assert_eq!(start, entries.len());
}

/// auto-compact-screen-120x40.json, classic-rounds: of the reads that several rounds share, the
/// ones of the Model's last message stay. A call of it that did not run joined no group, and its
/// row stays alone when none ran (not recorded).
#[test]
fn classic_compaction_keeps_the_reads_of_the_last_round() {
    let read = |id: &str| grouped::Folded {
        id: id.into(),
        kind: grouped::Kind::Read,
        path: Some(format!("{id}.txt")),
        failed: false,
        detail: None,
    };
    let group = |ids: &[&str]| Entry::Group(ids.iter().map(|id| read(id)).collect());
    let not_run = || Entry::Rows(vec!["Did not run 1 call".into()]);
    let after = || Entry::prompt("Queued.".into(), Vec::new());
    for (rows, last, kept) in [
        (
            vec![group(&["a", "b", "c"]), after()],
            &["c"][..],
            vec![group(&["c"]), after()],
        ),
        (
            vec![group(&["a", "b", "c"]), after()],
            &["b", "c"],
            vec![group(&["b", "c"]), after()],
        ),
        (
            vec![group(&["a", "b"]), not_run(), after()],
            &["b", "refused"],
            vec![group(&["b"]), not_run(), after()],
        ),
        (
            vec![group(&["a", "b"]), not_run(), after()],
            &["refused"],
            vec![not_run(), after()],
        ),
        (
            vec![not_run(), after()],
            &["refused"],
            vec![not_run(), after()],
        ),
    ] {
        let mut entries = Entries::from(vec![
            Entry::prompt("First.".into(), Vec::new()),
            group(&["old"]),
            Entry::reply("One.".into()),
        ]);
        entries.extend(rows);
        let banner = Entry::Compacted {
            path: None,
            command: None,
        };
        let end = entries.len();
        let calls = last.iter().map(|id| read_call(id, "notes.txt")).collect();
        rewind::replace_compacted(
            &mut entries,
            &mut Vec::new(),
            banner.clone(),
            "Short.".into(),
            Some(&Message::AssistantBlocks(calls)),
            end,
        );
        let mut want = vec![banner, Entry::Summary("Short.".into())];
        want.extend(kept);
        assert_eq!(entries, want, "{last:?}");
    }
}

/// Fullscreen keeps every Turn and puts the summary above the Model's last message, or after the
/// Turns when nothing of them is kept (compact-detail-120x40.json, fullscreen-plain and
/// fullscreen-one). The prompts `/rewind` offers and the rows a click opened stay their own, and a
/// reopened Session has the same entries.
#[test]
fn fullscreen_puts_the_summary_above_the_kept_reply() {
    for (lines, above) in [
        (&["Alpha", "Bravo", "/compact", "Charlie"][..], "Two"),
        (&["Alpha", "/compact", "Bravo"][..], "/compact"),
    ] {
        let scratch = Scratch::new("compact-place");
        let mut boot = Boot::default();
        let mut turns = vec![text("One"), text("Two"), text(SUMMARY), text("Three")];
        if lines.len() == 3 {
            turns.remove(1);
        }
        let path = rewind_path(&scratch.0);
        let (mut shell, _) = journal_shell(&mut boot, turns, allow_bash(), None, &path);
        shell.composer.set_renderer(Renderer::Fullscreen);
        for line in lines {
            if *line == "/compact" {
                // The last completion row, which the summary goes above when a reply is kept.
                let last = shell.transcript.len() - 1;
                shell.expanded.click(last, Instant::now());
            }
            shell.prompt(line);
        }
        let shown = |shell: &Shell<'_>| -> Vec<String> {
            let entries = shell.transcript.iter().map(|entry| match entry {
                Entry::Submitted { line, .. } | Entry::Reply { text: line, .. } => line.clone(),
                Entry::Summary(_) => "summary".to_owned(),
                _ => "row".to_owned(),
            });
            entries.collect()
        };
        let live = shown(&shell);
        let at = live.iter().position(|entry| entry == "summary").unwrap();
        assert_eq!(live[at + 1], above, "{live:?}");
        let [opened] = shell.expanded.opened() else {
            panic!("{:?}", shell.expanded.opened());
        };
        assert_eq!(
            live[opened + 1],
            if above == "Two" {
                "/compact"
            } else {
                "summary"
            }
        );
        // Going back to the prompt after the compaction leaves the summary and the command.
        shell.enter("/rewind");
        for key in [Key::Up, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        let last = *lines.last().unwrap();
        assert_eq!(shell.composer.draft().text(), last);
        let end = live.iter().position(|entry| entry == last).unwrap();
        assert_eq!(shown(&shell), live[..end], "{above}");
        shell.key(Key::CtrlU);

        let mut boot = Boot::default();
        let copy = scratch.0.join("copy.jsonl");
        std::fs::copy(&path, &copy).unwrap();
        let (reopened, _) = journal_shell(&mut boot, Vec::new(), allow_bash(), None, &copy);
        // A restore is journaled with what is sent next.
        assert_eq!(shown(&reopened), live, "{above}");
        // The first prompt takes the summary back with the Turns.
        shell.enter("/rewind");
        for key in [Key::Home, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.composer.draft().text(), "Alpha");
        assert_eq!(shown(&shell), Vec::<String>::new(), "{above}");
    }
}

/// A shell in `renderer` whose second Turn compacts between its two reads. With `escape`, Esc
/// stops that Turn before the shell looks at what came since the summary was asked for.
fn compacted_between_rounds<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    renderer: Renderer,
    escape: bool,
) -> (Shell<'a>, ToolRecord) {
    let root = &scratch.0;
    std::fs::create_dir_all(root.join(".ryuzi")).unwrap();
    let settings = r#"{"autoCompactWindow":100000}"#;
    std::fs::write(root.join(".ryuzi/settings.json"), settings).unwrap();
    let files = ["a.txt", "b.txt"].map(|name| (root.join(name), b"notes\n".to_vec()));
    let read = |id: &str| vec![read_call(id, root.join(id).to_str().unwrap())];
    let mut provider = anthropic();
    provider.input_tokens = 10;
    provider.prompt_tokens = [("Read them.".to_owned(), 100_000)].into();
    // The request for the summary, then the one that carries the read's result again.
    let asked = "Condense the conversation for the next turn. Preserve decisions, constraints, \
                 completed work and open requests. Do not call tools.\nReturn a concise \
                 <summary>...</summary> section.";
    let held = escape.then(|| [asked, "a.txt"].map(|asked| provider.hold_prompt(asked)));
    let turns = match escape {
        // The held replies take the places of the empty ones.
        true => vec![
            text("One."),
            read("a.txt"),
            vec![],
            vec![],
            text("After."),
            text("Again."),
        ],
        false => vec![
            text("One."),
            read("a.txt"),
            text(SUMMARY),
            read("b.txt"),
            text("Two."),
            text("Three."),
            text("After."),
        ],
    };
    let places = Places {
        working: vec![root.clone()],
        home: None,
    };
    let (mut shell, record) = tool_shell_with(
        boot,
        provider.turns(turns).shared(),
        Policy::default(),
        None,
        places,
        files.into(),
        true,
    );
    let writer = Writer::create(root.join("session.jsonl"), root, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.composer.set_renderer(renderer);
    shell.prompt("First.");
    if let Some([summary, reply]) = held {
        shell.enter("Read them.");
        shell.wait(|_| record.provider.requests().len() == 3);
        summary.send(text(SUMMARY)).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while record.provider.requests().len() < 4 {
            assert!(Instant::now() < until);
            thread::yield_now();
        }
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        drop(reply);
    } else {
        shell.prompt("Read them.");
        shell.prompt("Third.");
    }
    assert!(record.provider.requests()[2].context.compacting);
    (shell, record)
}

/// A prompt from before a compaction between tool rounds is restored with the conversation that
/// stood before it, one from after it with the summary and what the compaction kept.
#[test]
fn rewind_after_a_compaction_between_rounds_restores_the_conversation() {
    let before = [user("First."), Message::AssistantBlocks(text("One."))];
    for (renderer, escape, prompt, up, kept) in [
        (Renderer::Fullscreen, false, "First.", 3, Some(0)),
        (Renderer::Fullscreen, false, "Read them.", 2, Some(2)),
        (Renderer::Fullscreen, false, "Third.", 1, None),
        (Renderer::Classic, false, "Third.", 1, None),
        (Renderer::Fullscreen, true, "First.", 2, Some(0)),
        (Renderer::Fullscreen, true, "Read them.", 1, Some(2)),
    ] {
        let case = format!("{renderer:?} {escape} {prompt}");
        let scratch = Scratch::new("compact-rounds-rewind");
        let mut boot = Boot::default();
        let (mut shell, record) = compacted_between_rounds(&mut boot, &scratch, renderer, escape);
        shell.enter("/rewind");
        for _ in 0..up {
            shell.key(Key::Up);
        }
        shell.key(Key::Enter);
        shell.key(Key::Enter);
        assert_eq!(shell.composer.draft().text(), prompt, "{case}");
        shell.key(Key::CtrlU);
        shell.prompt("Go on.");
        let requests = record.provider.requests();
        let (last, sent) = requests.last().unwrap().messages.split_last().unwrap();
        assert_eq!(*last, user("Go on."), "{case}");
        match kept {
            Some(count) => assert_eq!(sent, &before[..count], "{case}"),
            None => {
                assert_eq!(sent.len(), 6, "{case}: {sent:#?}");
                assert!(matches!(&sent[0], Message::Summary(_)), "{case}");
                assert_eq!(sent[5], Message::AssistantBlocks(text("Two.")), "{case}");
            }
        }
    }
}

/// What starts the automatic compaction of [`restores_after_automatic`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Automatic {
    Prompt,
    Rounds,
    Scheduled,
    Twice,
}

/// The journal keeps a checkpoint at each automatic summary, which no point stands for. A prompt
/// after one is still restored from its own checkpoint, live, in the reopened Session, which shows
/// the same transcript, and after `/tui` there: with its files, and with the summary and the Turns
/// before it as the conversation the journal goes on with.
fn restores_after_automatic(kind: Automatic) {
    let after: &[&str] = match kind {
        Automatic::Prompt | Automatic::Scheduled => &["Bravo.", "Charlie.", "Delta."],
        Automatic::Rounds => &["Charlie.", "Delta."],
        Automatic::Twice => &["Again.", "Charlie.", "Delta."],
    };
    for renderer in [Renderer::Fullscreen, Renderer::Classic] {
        for reopened in [None, Some(Renderer::Fullscreen), Some(Renderer::Classic)] {
            for up in 1..=after.len() {
                restore_after_automatic(kind, after, renderer, reopened, up);
            }
        }
    }
}

/// Restores the files and the conversation at the `up`th prompt from the end, of those `after` the
/// compaction, and sends a prompt: in the Session itself, or once it was reopened in the same
/// `renderer` and then changed to the one `reopened` names.
fn restore_after_automatic(
    kind: Automatic,
    after: &[&str],
    renderer: Renderer,
    reopened: Option<Renderer>,
    up: usize,
) {
    let case = format!("{kind:?} {renderer:?} {reopened:?} {up}");
    let scratch = Scratch::new(&format!("auto-compact-restore-{kind:?}"));
    let root = &scratch.0;
    std::fs::create_dir_all(root.join(".ryuzi")).unwrap();
    let settings = r#"{"autoCompactWindow":100000}"#;
    std::fs::write(root.join(".ryuzi/settings.json"), settings).unwrap();
    let (new, notes) = (root.join("new.txt"), root.join("notes.txt"));
    let write = |id: &str, content: &str| vec![write_call(id, new.to_str().unwrap(), content)];
    let shell_on = |boot, provider: Recording| {
        let policy = Policy::new(
            &Launch {
                allow: vec![rule("Write")],
                ..Default::default()
            },
            &[],
            true,
        );
        let places = Places {
            working: vec![root.clone()],
            home: None,
        };
        let files = vec![(notes.clone(), b"notes\n".to_vec())];
        tool_shell_with(boot, provider.shared(), policy, None, places, files, true)
    };

    let mut provider = anthropic();
    provider.input_tokens = 10;
    let full: &[&str] = match kind {
        Automatic::Prompt | Automatic::Scheduled => &["Second."],
        Automatic::Rounds => &["Bravo."],
        Automatic::Twice => &["Second.", "Bravo."],
    };
    provider.prompt_tokens = full.iter().map(|p| (p.to_string(), 100_000)).collect();
    let mut turns = vec![text("One."), text("Two.")];
    let [first, last] = ["Part one.", "Part two."];
    let summary = |part: &str| text(&format!("<summary>{part}</summary>"));
    if kind == Automatic::Rounds {
        let mid = root.join("mid.txt");
        turns.push(vec![read_call("read", notes.to_str().unwrap())]);
        turns.push(summary(first));
        turns.push(vec![read_call("again", notes.to_str().unwrap())]);
        turns.push(vec![write_call("mid", mid.to_str().unwrap(), "mid\n")]);
    } else {
        turns.push(summary(first));
    }
    turns.push(text("Three."));
    if kind == Automatic::Twice {
        turns.extend([summary(last), text("Four.")]);
    }
    turns.extend([write("one", "one\n"), text("Five.")]);
    turns.extend([write("two", "two\n"), text("Six."), text("After.")]);
    let mut boot = Boot::default();
    let (mut shell, record) = shell_on(&mut boot, provider.turns(turns));
    let path = rewind_path(root);
    open_in(&mut shell, &path, renderer);
    let later = after.iter().copied().filter(|line| *line != "Bravo.");
    for line in ["First.", "Second.", "Bravo."].into_iter().chain(later) {
        if line == "Bravo." && kind == Automatic::Scheduled {
            super::scheduled::plant(&record, super::scheduled::job(line, 0.0));
            shell.tick(Instant::now());
            shell.wait(|shell| !shell.conversation.busy());
        } else {
            shell.prompt(line);
        }
        for (path, bytes) in record.files.lock().unwrap().iter() {
            std::fs::write(path, bytes).unwrap();
        }
    }
    let requests = record.provider.requests();
    let compacting = requests.iter().filter(|r| r.context.compacting).count();
    assert_eq!(
        compacting,
        1 + usize::from(kind == Automatic::Twice),
        "{case}"
    );
    assert_eq!(std::fs::read_to_string(&new).unwrap(), "two\n", "{case}");
    let mut second = Boot::default();
    if let Some(renderer_after) = reopened {
        let mut live = shell.transcript.to_vec();
        drop(shell);
        shell = shell_on(&mut second, anthropic().turns(vec![text("After.")])).0;
        open_in(&mut shell, &path, renderer);
        let mut again = shell.transcript.to_vec();
        if kind == Automatic::Scheduled {
            // Where the live Session says that a job runs, the reopened one shows its prompt.
            let same = |entry: &Entry| match entry {
                Entry::Summary(_) => false,
                Entry::Row(row) => !row.starts_with("∷ Running scheduled task"),
                Entry::Submitted { line, .. } => line != "Bravo.",
                _ => true,
            };
            live.retain(same);
            again.retain(same);
        }
        assert_eq!(again, live, "{case}");
        shell.composer.set_renderer(renderer_after);
        shell
            .conversation
            .set_classic(renderer_after == Renderer::Classic);
    }

    shell.enter("/rewind");
    let screen = shell.screen();
    let panel = screen.iter().position(|row| row == "  Rewind").unwrap();
    // The rows under the prompts name the changed file by its path.
    let listed = screen[panel..].iter();
    let listed = listed.map(|row| row.trim().rsplit(MAIN_SEPARATOR).next().unwrap());
    let listed: Vec<&str> = listed.filter(|row| !row.is_empty()).collect();
    let mut offered = Vec::new();
    for line in after {
        offered.push(*line);
        offered.push(match *line {
            "Charlie." => "new.txt +1",
            "Delta." => "new.txt +1 -1",
            _ => "No code changes",
        });
    }
    offered.push("❯ (current)");
    let end = listed.len() - 1;
    assert_eq!(listed[end - offered.len()..end], offered, "{case}");
    for _ in 0..up {
        shell.key(Key::Up);
    }
    shell.key(Key::Enter);
    let both = "  ❯ 1. Restore code and conversation";
    assert!(shell.screen().iter().any(|row| row == both), "{case}");
    shell.key(Key::Enter);
    let at = after.len() - up;
    assert_eq!(shell.composer.draft().text(), after[at], "{case}");
    let left = std::fs::read_to_string(&new).ok();
    let want = (after[at] == "Delta.").then(|| "one\n".to_owned());
    assert_eq!(left, want, "{case}");

    // The conversation that the journal goes on with.
    shell.key(Key::CtrlU);
    shell.prompt("After.");
    drop(shell);
    let (_, records) = Writer::open(path, root, Entrypoint::Shell).unwrap();
    let history = journal::reopen(records).history;
    let kept = history.iter().filter_map(|message| match message {
        Message::Summary(text) => [first, last].into_iter().find(|part| text.contains(part)),
        Message::User(line) => Some(line.as_str()),
        _ => None,
    });
    let summary = if kind == Automatic::Twice {
        last
    } else {
        first
    };
    let want = [summary].into_iter().chain(after[..at].iter().copied());
    let want: Vec<&str> = want.chain(["After."]).collect();
    assert_eq!(kept.collect::<Vec<_>>(), want, "{case}");
}

#[test]
fn rewind_after_a_compaction_before_a_prompt_uses_the_prompts_checkpoint() {
    restores_after_automatic(Automatic::Prompt);
}

#[test]
fn rewind_after_a_compaction_between_rounds_uses_the_later_prompts_checkpoint() {
    restores_after_automatic(Automatic::Rounds);
}

#[test]
fn rewind_after_a_compaction_before_a_due_job_uses_the_jobs_checkpoint() {
    restores_after_automatic(Automatic::Scheduled);
}

#[test]
fn rewind_after_two_automatic_compactions_uses_the_later_prompts_checkpoint() {
    restores_after_automatic(Automatic::Twice);
}

/// Esc takes back a prompt that a compaction went before: the journal goes on after the summary.
/// Reopened, the Session shows the same, and a command that ran next is no point.
#[test]
fn a_prompt_taken_back_after_its_compaction_leaves_the_summary() {
    for renderer in [Renderer::Fullscreen, Renderer::Classic] {
        let scratch = Scratch::new("auto-compact-withdrawn");
        let root = &scratch.0;
        std::fs::create_dir_all(root.join(".ryuzi")).unwrap();
        let settings = r#"{"autoCompactWindow":100000}"#;
        std::fs::write(root.join(".ryuzi/settings.json"), settings).unwrap();
        let mut provider = anthropic();
        provider.prompt_tokens = [("Second.".to_owned(), 100_000)].into();
        let reply = provider.hold_prompt("Third.");
        // The held reply takes the place of the empty one.
        let turns = vec![text("One."), text("Two."), text(SUMMARY), vec![]];
        let places = Places {
            working: vec![root.clone()],
            home: None,
        };
        let mut boot = Boot::default();
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.turns(turns).shared(),
            Policy::default(),
            None,
            places,
            Vec::new(),
            true,
        );
        let path = rewind_path(root);
        open_in(&mut shell, &path, renderer);
        shell.prompt("First.");
        shell.prompt("Second.");
        shell.enter("Third.");
        shell.wait(|_| record.provider.requests().len() == 4);
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        drop(reply);
        assert_eq!(shell.composer.draft().text(), "Third.", "{renderer:?}");
        shell.key(Key::CtrlU);
        shell.enter("/context");
        shell.wait(|shell| !shell.conversation.busy());
        shell.prompt("After.");
        let live = std::mem::take(&mut shell.transcript);
        drop(shell);
        let (_, records) = Writer::open(path.clone(), root, Entrypoint::Shell).unwrap();
        let history = journal::reopen(records).history;
        assert!(
            matches!(&history[..], [Message::Summary(_), Message::AssistantBlocks(two),
                Message::User(after), Message::AssistantBlocks(_)]
                if *two == text("Two.") && after == "After."),
            "{renderer:?}: {history:#?}"
        );
        let mut boot = Boot::default();
        let provider = anthropic().shared();
        let places = Places {
            working: vec![root.clone()],
            home: None,
        };
        let (mut shell, _) = tool_shell_with(
            &mut boot,
            provider,
            Policy::default(),
            None,
            places,
            Vec::new(),
            true,
        );
        open_in(&mut shell, &path, renderer);
        assert_eq!(shell.transcript, live, "{renderer:?}");
        shell.enter("/rewind");
        let screen = shell.screen();
        let panel = screen.iter().position(|row| row == "  Rewind").unwrap();
        let prompts = ["    First.", "    Second.", "    /context", "    After."];
        let listed = screen[panel..]
            .iter()
            .filter(|row| prompts.contains(&row.as_str()));
        assert_eq!(listed.collect::<Vec<_>>(), ["    After."], "{renderer:?}");
    }
}

/// Esc can stop the Turn before the shell sees that a compaction between its rounds ended. The
/// classic renderer's screen still starts at it, and /rewind offers no prompt from before it.
#[test]
fn classic_escape_after_a_compaction_between_rounds_shows_it() {
    let scratch = Scratch::new("compact-rounds-escape");
    let mut boot = Boot::default();
    let (mut shell, _) = compacted_between_rounds(&mut boot, &scratch, Renderer::Classic, true);
    assert!(
        matches!(
            &shell.transcript[..],
            [Entry::Compacted { .. }, Entry::Summary(_), Entry::Group(reads), Entry::Row(row)]
                if reads.len() == 1 && row.starts_with("∷ Interrupted")
        ),
        "{:#?}",
        shell.transcript
    );
    shell.enter("/rewind");
    let screen = shell.screen();
    assert!(
        screen
            .iter()
            .any(|row| row == "  Nothing to rewind to yet."),
        "{screen:#?}"
    );
    // The next prompt's checkpoint comes after the summary's.
    shell.key(Key::Esc);
    shell.prompt("Later.");
    shell.enter("/rewind");
    for key in [Key::Up, Key::Enter, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "Later.");
    shell.key(Key::CtrlU);
    shell.prompt("After.");
    drop(shell);
    let path = scratch.0.join("session.jsonl");
    let (_, records) = Writer::open(path, &scratch.0, Entrypoint::Shell).unwrap();
    let history = journal::reopen(records).history;
    assert!(matches!(history[0], Message::Summary(_)), "{history:#?}");
    assert!(!history.contains(&user("Later.")), "{history:#?}");
}

/// The later Turns are cut from the history by the journal. When it cannot be read, or keeps
/// nothing, the screen keeps them, as the next request does.
#[test]
fn classic_rewind_without_its_journal_keeps_the_later_turns() {
    for saved in [true, false] {
        without_its_journal(saved);
    }
}

fn without_its_journal(saved: bool) {
    let scratch = Scratch::new("compact-unread");
    let mut boot = Boot::default();
    let turns = [
        text("One"),
        text("Two"),
        text(SUMMARY),
        text("Three"),
        text("Four"),
    ];
    let path = rewind_path(&scratch.0);
    let (mut shell, record) = match saved {
        true => journal_shell(&mut boot, turns.into(), allow_bash(), None, &path),
        false => tool_shell(&mut boot, turns.into(), allow_bash(), None),
    };
    if !saved {
        let recorder = Recorder::new(Box::new(crate::application::session::Unsaved));
        shell
            .conversation
            .open_journal(recorder, &Reopened::default());
    }
    shell.composer.set_renderer(Renderer::Classic);
    for line in ["Alpha", "Bravo", "/compact", "Charlie"] {
        shell.prompt(line);
    }
    if saved {
        std::fs::write(&path, "").unwrap();
    }
    shell.enter("/rewind");
    for key in [Key::Home, Key::Enter, Key::Enter, Key::Esc, Key::Esc] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "", "{saved}");
    let screen = shell.screen();
    assert!(
        screen.iter().any(|r| r == "● Three"),
        "{saved}: {screen:#?}"
    );
    shell.prompt("Delta");
    let requests = record.provider.requests();
    let messages = &requests.last().unwrap().messages;
    assert!(
        messages.contains(&user("Charlie")),
        "{saved}: {messages:#?}"
    );
}

/// compact-resume-120x40.json: a restore in a reopened compacted Session rebuilds the screen from
/// the journal where a rewind summary covered the prompt. The classic screen still starts at the
/// compaction, fullscreen shows every Turn, and neither offers a prompt from before it.
#[test]
fn a_rebuilt_screen_of_a_reopened_session_keeps_its_compaction() {
    for renderer in [Renderer::Classic, Renderer::Fullscreen] {
        let scratch = Scratch::new("compact-rebuilt");
        let mut boot = Boot::default();
        let path = rewind_path(&scratch.0);
        let turns = ["One", "Two", SUMMARY, "Three"].map(text);
        let (mut shell, _) = journal_shell(&mut boot, turns.into(), allow_bash(), None, &path);
        for line in ["Alpha", "Bravo", "/compact", "Charlie"] {
            shell.prompt(line);
        }
        drop(shell);
        let turns = ["Four", SUMMARY, "Five"].map(text);
        let (mut shell, record) = tool_shell(&mut boot, turns.into(), allow_bash(), None);
        open_in(&mut shell, &path, renderer);
        let classic = renderer == Renderer::Classic;
        shell.prompt("Delta");
        summary_at(&mut shell, 1, false);
        shell.key(Key::CtrlU);
        shell.enter("/rewind");
        for key in [Key::Up, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.composer.draft().text(), "Delta", "{renderer:?}");
        shell.key(Key::CtrlU);
        let screen = shell.screen();
        let shows = |screen: &[String], text: &str| screen.iter().any(|r| r.contains(text));
        assert!(!shows(&screen, "Summarized"), "{screen:#?}");
        assert!(shows(&screen, "● Three"), "{screen:#?}");
        assert_eq!(shows(&screen, "Alpha"), !classic, "{screen:#?}");
        assert_eq!(shows(&screen, rewind::COMPACTED_BANNER), classic);
        shell.enter("/rewind");
        let screen = shell.screen();
        let panel = screen.iter().position(|r| r == "  Rewind").unwrap();
        let offered = &screen[panel..];
        assert!(offered.contains(&"    /compact".to_owned()), "{offered:#?}");
        assert!(offered.contains(&"    Charlie".to_owned()), "{offered:#?}");
        assert!(!shows(offered, "Alpha") && !shows(offered, "Bravo"));
        shell.key(Key::Esc);
        shell.prompt("Echo");
        let requests = record.provider.requests();
        let messages = &requests.last().unwrap().messages;
        assert!(matches!(messages[0], Message::Summary(_)));
        assert_eq!(messages[1], Message::AssistantBlocks(text("Two")));
        assert_eq!(messages[2], user("Charlie"));
    }
}

/// `/resume` in a running Session, itself compacted, opens a compacted one as a launch does: the
/// screen it had, and its own points.
#[test]
fn resume_in_a_running_session_opens_a_compacted_one() {
    for renderer in [Renderer::Classic, Renderer::Fullscreen] {
        let scratch = Scratch::new("compact-resumed-inside");
        let mut boot = Boot::default();
        let turns = ["One", "Two", SUMMARY, "Three", "Four", SUMMARY, "Five"].map(text);
        let (mut shell, record) = tool_shell(&mut boot, turns.into(), allow_bash(), None);
        shell.workspace = scratch.0.clone();
        shell.session_data = Some(scratch.0.join("data"));
        shell.composer.set_renderer(renderer);
        assert!(shell.clear("/clear".into()));
        let session = shell.session.clone();
        for line in ["Alpha", "Bravo", "/compact", "Charlie"] {
            shell.prompt(line);
        }
        let shown = shell.transcript.clone();
        assert!(shell.clear("/clear".into()));
        for line in ["Delta", "/compact"] {
            shell.prompt(line);
        }
        let source = Resume::Argument {
            line: format!("/resume {session}"),
            value: session,
        };
        let resumed = shell.resume_selected(source, None, |_, _| {
            Ok(super::super::dialogs::Answer::Proceed)
        });
        assert!(resumed.unwrap());
        assert_eq!(shell.transcript, shown, "{renderer:?}");
        shell.enter("/rewind");
        for key in [Key::Up, Key::Up, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.composer.draft().text(), "/compact ", "{renderer:?}");
        shell.key(Key::CtrlU);
        shell.prompt("Echo");
        let requests = record.provider.requests();
        let messages = &requests.last().unwrap().messages;
        assert!(matches!(messages[0], Message::Summary(_)), "{messages:#?}");
        assert_eq!(
            messages[1..],
            [Message::AssistantBlocks(text("Two")), user("Echo")],
            "{renderer:?}"
        );
    }
}

/// A rewind summary after a compaction leaves the compaction's banner alone at the top, and
/// restoring the prompt it covered takes the summary back.
#[test]
fn classic_rewind_summary_after_a_compaction_keeps_one_banner() {
    let scratch = Scratch::new("compact-then-summary");
    let mut boot = Boot::default();
    let turns = [
        text("One"),
        text("Two"),
        text(SUMMARY),
        text("Three"),
        text("Four"),
        text(SUMMARY),
        text("Five"),
    ];
    let path = rewind_path(&scratch.0);
    let (mut shell, record) = journal_shell(&mut boot, turns.into(), allow_bash(), None, &path);
    shell.composer.set_renderer(Renderer::Classic);
    for line in ["Alpha", "Bravo", "/compact", "Charlie", "Delta"] {
        shell.prompt(line);
    }
    summary_at(&mut shell, 1, false);
    shell.key(Key::CtrlU);
    let screen = shell.screen();
    let rows = |screen: &[String], text: &str| screen.iter().filter(|r| r.contains(text)).count();
    assert_eq!(rows(&screen, "Conversation compacted"), 1, "{screen:#?}");
    assert_eq!(rows(&screen, "Summarized conversation"), 1, "{screen:#?}");
    shell.enter("/rewind");
    for key in [Key::Up, Key::Enter, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "Delta");
    shell.key(Key::CtrlU);
    let screen = shell.screen();
    assert_eq!(rows(&screen, "Summarized conversation"), 0, "{screen:#?}");
    assert_eq!(rows(&screen, "● Three"), 1, "{screen:#?}");
    // The rebuild from the journal starts at the compaction too.
    assert_eq!(rows(&screen, "Conversation compacted"), 1, "{screen:#?}");
    assert_eq!(rows(&screen, "● One"), 0, "{screen:#?}");
    shell.prompt("Echo");
    let requests = record.provider.requests();
    let messages = &requests.last().unwrap().messages;
    assert!(matches!(messages[0], Message::Summary(_)));
    assert_eq!(
        messages[2..],
        [
            user("Charlie"),
            Message::AssistantBlocks(text("Three")),
            user("Echo")
        ]
    );
}

/// An interrupted summary and one that cannot be saved leave every Turn on the classic screen.
#[test]
fn classic_compaction_that_does_not_finish_keeps_the_turns() {
    for save in [true, false] {
        let scratch = Scratch::new("compact-unfinished");
        let mut boot = Boot::default();
        let (provider, release) = anthropic().gated(&[SUMMARY]);
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            allow_bash(),
            None,
            read_places(),
            vec![],
            true,
        );
        let path = rewind_path(&scratch.0);
        let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        shell.composer.set_renderer(Renderer::Classic);
        let answer = || (0..3).for_each(|_| release.send(()).unwrap());
        for line in ["Alpha", "Bravo"] {
            answer();
            shell.prompt(line);
        }
        let journal = std::fs::metadata(&path).unwrap().permissions();
        if save {
            shell.enter("/compact");
            shell.wait(|_| record.provider.requests().len() == 3);
            shell.key(Key::Esc);
        } else {
            let mut closed = journal.clone();
            closed.set_readonly(true);
            std::fs::set_permissions(&path, closed).unwrap();
            answer();
            shell.prompt("/compact");
        }
        shell.wait(|s| !s.conversation.busy());
        std::fs::set_permissions(&path, journal).unwrap();
        let screen = shell.screen();
        for line in ["❯ Alpha", "❯ Bravo"] {
            assert!(screen.iter().any(|r| r == line), "{save}: {screen:#?}");
        }
        assert!(
            !screen.iter().any(|r| r.contains("Conversation compacted")),
            "{save}: {screen:#?}"
        );
        let said = screen.iter().any(|r| r.contains("Could not save"));
        assert_eq!(said, !save, "{screen:#?}");
    }
}

/// rewind-edges-120x40.json, oneprompt.
#[test]
fn rewind_empty_and_one_prompt() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("oneprompt");
    let (mut shell, _) = rewind_shell(&mut boot, &scratch, 0);
    shell.enter("/rewind");
    rewind_rows(&shell, EDGES, 0, 34);
    shell.key(Key::Enter);
    rewind_rows(&shell, EDGES, 0, 34);
    shell.key(Key::Esc);
    shell.prompt("Alpha topic.");
    shell.enter("/rewind");
    rewind_rows(&shell, EDGES, 2, 27);
    for key in [Key::Up, Key::Up, Key::Enter] {
        shell.key(key);
    }
    rewind_rows(&shell, EDGES, 3, 25);
}

/// rewind-picker-open-cancel-120x40.json, including the aliases and both double Esc paths.
#[test]
fn rewind_picker_moves_without_wrapping_and_cancels_without_writing() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("picker");
    let (mut shell, record) = rewind_shell(&mut boot, &scratch, 3);
    let journal = || std::fs::read(rewind_path(&scratch.0)).unwrap();
    let before = journal();
    let original = shell.screen();
    for command in ["/rewind", "/undo", "/checkpoint"] {
        typed(&mut shell, command);
        // The description's column follows Ryuzi's own list of commands, so the label with
        // an alias is cut at its start where the comparator's wider column shows it whole.
        let label = if command == "/rewind" {
            "  ❯ /rewind ".to_owned()
        } else {
            format!("({}) ", &command[1..])
        };
        let row = &shell.screen()[35];
        assert!(row.contains(&label), "{row}");
        assert!(
            row.ends_with(" Restore earlier code, conversation, or both"),
            "{row}"
        );
        shell.key(Key::Enter);
        rewind_rows(&shell, PICKER, 4, 21);
        shell.key(Key::Enter);
        assert_eq!(shell.screen(), original);
    }
    shell.key(Key::Esc);
    assert_eq!(shell.screen(), original);
    shell.key(Key::Esc);
    rewind_rows(&shell, PICKER, 4, 21);
    for (key, row) in [(Key::Up, 32), (Key::Up, 29), (Key::Up, 26), (Key::Up, 26)] {
        shell.key(key);
        assert!(shell.screen()[row].starts_with("  ❯ "));
    }
    rewind_rows(&shell, PICKER, 5, 26);
    for row in [29, 32, 35, 35] {
        shell.key(Key::Down);
        assert!(shell.screen()[row].starts_with("  ❯ "));
    }
    rewind_rows(&shell, PICKER, 6, 26);
    let mut parser = keys::Parser::default();
    for (input, row) in [
        ("k", 32),
        ("j", 35),
        ("\x10", 32),
        ("\x0e", 35),
        ("\x1b[H", 26),
        ("\x1b[F", 35),
        ("\x1b[5~", 35),
        ("\x1b[6~", 35),
    ] {
        for key in parser.push(input) {
            shell.input(key, Instant::now(), WIDTH, HEIGHT);
        }
        assert!(shell.screen()[row].starts_with("  ❯ "), "{input:?}");
    }
    shell.key(Key::Up);
    shell.key(Key::Esc);
    assert_eq!(shell.screen(), original);
    typed(&mut shell, "draft");
    shell.key(Key::Esc);
    assert_eq!(
        shell.screen()[35],
        format!("{}esc again to clear", " ".repeat(100))
    );
    assert_eq!(shell.key(Key::Esc), [Effect::History("draft".into())]);
    assert_eq!(shell.screen(), original);
    assert_eq!(record.provider.requests().len(), 5);
    assert_eq!(journal(), before);
}

/// rewind-confirmation-120x40.json and rewind-edges-120x40.json oneprompt.
#[test]
fn rewind_confirmation_previews_the_restore_and_keeps_the_picker_focus() {
    const CONFIRM: &str = include_str!(
        "../../../../../../../tests/fixtures/sessions/rewind-confirmation-120x40.json"
    );
    let mut boot = Boot::default();
    let scratch = Scratch::new("confirm");
    let (mut shell, record) = rewind_shell(&mut boot, &scratch, 4);
    let journal = || std::fs::read(rewind_path(&scratch.0)).unwrap();
    let before = journal();
    shell.enter("/rewind");
    shell.key(Key::Up);
    shell.key(Key::Enter);
    rewind_rows(&shell, CONFIRM, 1, 25);
    for i in 2..=4 {
        shell.key(Key::Down);
        rewind_rows(&shell, CONFIRM, i, 25);
        if i == 2 {
            assert_eq!(
                shell.conversation.panel_cursor(WIDTH, HEIGHT),
                Some((11, 50))
            );
        }
    }
    shell.key(Key::Down);
    rewind_rows(&shell, CONFIRM, 1, 25);
    shell.key(Key::Up);
    rewind_rows(&shell, CONFIRM, 4, 25);
    shell.key(Key::Esc);
    rewind_rows(&shell, CONFIRM, 6, 18);
    shell.key(Key::Esc);
    shell.enter("/rewind");
    for key in [Key::Up, Key::Up, Key::Enter] {
        shell.key(key);
    }
    rewind_rows(&shell, CONFIRM, 7, 20);
    // Only the summarize options stay here. Enter/1 and 3 now perform the
    // restores in rewind-both-120x40.json and rewind-files-120x40.json.
    for key in [Key::Char('4'), Key::Char('5')] {
        shell.key(key);
        rewind_rows(&shell, CONFIRM, 7, 20);
    }
    let unchanged = "  The conversation will be unchanged.";
    let same_code = "  The code will be unchanged.";
    let restored = "  The code will be restored -2 in new.txt.";
    let cut = "  The conversation goes back to before this message.";
    for (index, preview) in [
        vec![cut, same_code],
        vec![unchanged, restored],
        vec!["  Messages after this point will be summarized."],
        vec![
            "  Earlier messages will be summarized. This message and later ones stay as they are.",
        ],
        vec![unchanged, same_code],
        vec![cut, restored],
    ]
    .into_iter()
    .enumerate()
    {
        shell.key(Key::Down);
        let screen = shell.screen();
        assert_eq!(screen[30 - preview.len()..30], preview);
        assert_eq!(screen[22 - preview.len()], overline());
        assert!(screen[31 + (index + 1) % 6].starts_with("  ❯ "));
        rewind_rows(&shell, CONFIRM, 7, 38);
    }
    for (step, keys) in [
        (9, vec![Key::Up, Key::Enter]),
        (10, vec![Key::Up, Key::Enter]),
        (11, vec![Key::Esc, Key::Up, Key::Enter]),
        (12, vec![Key::Char('6')]),
    ] {
        for key in keys {
            shell.key(key);
        }
        rewind_rows(&shell, CONFIRM, step, 18);
    }
    shell.key(Key::Esc);
    assert_eq!(record.provider.requests().len(), 6);
    assert_eq!(journal(), before);
}

/// ADR 0054 also applies to the new path fields of rewind-backups-120x40.json.
#[test]
fn rewind_metadata_masks_known_credentials_without_changing_backup_bytes() {
    let scratch = Scratch::new("rewind-mask");
    let ws = &scratch.0;
    let path = ws.join(ANTHROPIC_KEY).join("notes.txt");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let writer = Writer::create(rewind_path(ws), ws, Entrypoint::Shell);
    let root = ws.join("file-history").join(REWIND_ID);
    let mut recorder = Recorder::new(Box::new(writer));
    let mut chat = chat(&[anthropic().shared()]);
    chat.login("anthropic").unwrap();
    recorder.protect(chat.credential_mask());
    let model = chat.active().unwrap();
    recorder.prompt("First.", model).unwrap();
    recorder
        .message(&Message::AssistantBlocks(text("Edit.")))
        .unwrap();
    let change = crate::application::tools::Change {
        path,
        before: Some(b"before".to_vec()),
        after: b"after".to_vec(),
        cell: None,
    };
    std::fs::write(&change.path, &change.after).unwrap();
    recorder.track(&change).unwrap();
    recorder.prompt("Next.", model).unwrap();
    let journal = std::fs::read_to_string(rewind_path(ws)).unwrap();
    assert!(!journal.contains(ANTHROPIC_KEY));
    assert_eq!(journal.matches("<token>").count(), 4);
    let mut versions: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    versions.sort();
    assert_eq!(versions.len(), 2);
    assert_eq!(std::fs::read(&versions[0]).unwrap(), b"before");
    assert_eq!(std::fs::read(&versions[1]).unwrap(), b"after");
}

/// A prompt withdrawn with Esc before any reply is back in the composer and is nothing to go
/// back to.
#[test]
fn rewind_does_not_offer_a_withdrawn_prompt() {
    let (provider, release) = anthropic().gated(&["Reply."]);
    let provider = provider.shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    shell.enter("Withdrawn topic.");
    shell.wait(|_| provider.requests().len() == 1);
    shell.key(Key::Esc);
    assert_eq!(shell.composer.draft().text(), "Withdrawn topic.");
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    assert!(shell.composer.draft().is_empty());
    shell.enter("/rewind");
    let screen = shell.screen();
    assert!(
        screen
            .iter()
            .any(|row| row == "  Nothing to rewind to yet."),
        "{screen:#?}"
    );
    drop(release);
}

/// rewind-edges-120x40.json, compact. Earlier prompts remain and the later
/// prompt is still found by its own number when choosing its parent.
#[test]
fn rewind_after_a_summary_keeps_the_later_prompts_parent() {
    let scratch = Scratch::new("rewind-summary");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let turns = [
        "Alpha reply.",
        "<summary>The summary.</summary>",
        "Bravo reply.",
        "Charlie reply.",
    ];
    let (mut shell, _) = journal_shell(
        &mut boot,
        turns.into_iter().map(text).collect(),
        allow_bash(),
        None,
        &path,
    );
    shell.prompt("Alpha topic.");
    shell.prompt("/compact");
    shell.enter("/rewind");
    let screen = shell.screen();
    assert_eq!(screen[29], "    Alpha topic.");
    assert_eq!(screen[32], "    /compact");
    shell.key(Key::Esc);
    shell.prompt("Bravo topic.");
    shell.enter("/rewind");
    for key in [Key::Up, Key::Enter, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "Bravo topic.");
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    shell.prompt("Charlie topic.");
    drop(shell);
    let raw = std::fs::read_to_string(&path).unwrap();
    let parent = |prompt: &str| {
        raw.lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .find(|record| record["message"]["content"] == prompt)
            .map(|record| record["parentUuid"].clone())
            .unwrap()
    };
    assert!(parent("Bravo topic.").is_string());
    assert_eq!(parent("Charlie topic."), parent("Bravo topic."));
}

/// rewind-conversation-120x40.json: selection alone writes nothing.
#[test]
fn rewind_conversation_by_digit_does_not_write() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("rewind-digit");
    let (mut shell, record) = rewind_shell(&mut boot, &scratch, 3);
    let journal = || std::fs::read(rewind_path(&scratch.0)).unwrap();
    let before = journal();
    let copies = || {
        std::fs::read_dir(scratch.0.join("file-history").join(REWIND_ID))
            .unwrap()
            .count()
    };
    assert_eq!(copies(), 2);
    shell.enter("/rewind");
    for key in [Key::Up, Key::Enter, Key::Char('2')] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "Write a new file.");
    assert!(!shell
        .screen()
        .iter()
        .any(|row| row.contains("Charlie reply.")));
    assert_eq!(journal(), before);
    assert_eq!(copies(), 2);
    assert!(scratch.0.join("new.txt").is_file());
    assert_eq!(record.provider.requests().len(), 5);
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    shell.enter("/rewind");
    // Before "After restore." is submitted, the Edit is the last of two prompts.
    assert_eq!(shell.screen()[33], "    2 files changed +3 -1");
    for key in [Key::Home, Key::Enter, Key::Char('2')] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "Alpha topic.");
    assert_eq!(journal(), before);
}

/// Ends the test process unless what it returns is dropped within `limit`, so that a test whose
/// regression would block on a lock forever, where no wait can time out, fails instead of hanging
/// the run.
#[cfg(windows)]
fn watchdog(name: &'static str, limit: Duration) -> std::sync::mpsc::Sender<()> {
    let (finished, watched) = std::sync::mpsc::channel::<()>();
    thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = watched.recv_timeout(limit) {
            eprintln!("{name} still runs after {limit:?}: a lock is held across a wait");
            std::process::abort();
        }
    });
    finished
}

/// The changes the panel saved, each as '{change} {source} {kind} {rule}' or 'remember {folder}'.
type FileLog = Arc<Mutex<Vec<String>>>;

/// The settings files, as a log of the changes saved, and the disk, as `files` and their
/// folders. The settings file of a source in `refused` takes no change.
struct MemoryFiles {
    log: FileLog,
    files: Vec<PathBuf>,
    refused: Vec<Source>,
}

impl MemoryFiles {
    fn save(&mut self, source: Source, line: String) -> Result<(), NotSaved> {
        if self.refused.contains(&source) {
            return Err(NotSaved {
                source,
                file: Some(PathBuf::from(r"D:\p\ws\.ryuzi\settings.local.json")),
                reason: "Access is denied. (os error 5)".to_owned(),
            });
        }
        self.log.lock().unwrap().push(line);
        Ok(())
    }
}

impl Files for MemoryFiles {
    fn add_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), NotSaved> {
        let line = format!("add {source:?} {} {}", kind.name(), rule.text());
        self.save(source, line)
    }

    fn delete_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), NotSaved> {
        let line = format!("delete {source:?} {} {}", kind.name(), rule.text());
        self.save(source, line)
    }

    fn remember_directory(&mut self, folder: &Path) -> Result<(), NotSaved> {
        self.save(Source::Local, format!("remember {}", folder.display()))
    }

    fn exists(&self, path: &Path) -> bool {
        self.is_dir(path) || self.files.iter().any(|file| file == path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.files
            .iter()
            .any(|file| file.ancestors().skip(1).any(|folder| folder == path))
    }

    fn directories(&self, path: &Path) -> Box<dyn Iterator<Item = String>> {
        let mut names = Vec::new();
        for file in &self.files {
            let Ok(relative) = file.strip_prefix(path) else {
                continue;
            };
            let mut parts = relative.iter();
            if let (Some(name), Some(_)) = (parts.next(), parts.next()) {
                let name = name.to_string_lossy().into_owned();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Box::new(names.into_iter())
    }
}

fn rule(text: &str) -> Rule {
    Rule::parse(text).unwrap()
}

/// The comparator's seeded case: a rule of each kind in each settings file, and a command-line
/// allow and deny rule.
fn seeded() -> (Launch, Vec<(Source, SourceSettings)>) {
    let launch = Launch {
        allow: vec![rule("Bash(echo cli-allow)")],
        deny: vec![rule("Bash(echo cli-deny)")],
        ..Launch::default()
    };
    let sources = [
        (Source::User, "user"),
        (Source::Project, "project"),
        (Source::Local, "local"),
    ]
    .map(|(source, name)| {
        let settings = SourceSettings {
            allow: vec![rule(&format!("Bash(echo {name}-allow)"))],
            ask: vec![rule(&format!("Bash(echo {name}-ask)"))],
            deny: vec![rule(&format!("Bash(echo {name}-deny)"))],
            ..SourceSettings::default()
        };
        (source, settings)
    });
    (launch, sources.to_vec())
}

/// A shell in D:\p\ws whose Session runs under the rules of `launch` and `sources`, whose panel
/// saves into a log, with `files` for the Session's effects to find (a file's folder exists).
pub(super) fn panel_shell<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    rules: (Launch, Vec<(Source, SourceSettings)>),
    files: Vec<(PathBuf, Vec<u8>)>,
    context: Option<Context>,
) -> (Shell<'a>, ToolRecord, FileLog) {
    refusing_shell(boot, turns, rules, files, context, Vec::new(), None)
}

/// [`panel_shell`], whose settings files of `refused` take no change, with `home` as the home
/// directory.
fn refusing_shell<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    (launch, sources): (Launch, Vec<(Source, SourceSettings)>),
    files: Vec<(PathBuf, Vec<u8>)>,
    context: Option<Context>,
    refused: Vec<Source>,
    home: Option<PathBuf>,
) -> (Shell<'a>, ToolRecord, FileLog) {
    let sources: Vec<(Source, &SourceSettings)> = sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let policy = Policy::new(&launch, &sources, true);
    let places = Places {
        working: vec![PathBuf::from(fixture_path!("ws"))],
        home,
    };
    let provider = anthropic().turns(turns).shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    if let Some(context) = context {
        chat.set_context(context);
    }
    let (conversation, _) = talk(chat);
    let ran = Arc::new(Mutex::new(Vec::new()));
    let disk = files.iter().map(|(file, _)| file.clone()).collect();
    let files = Arc::new(Mutex::new(files));
    let ended = Arc::new(Mutex::new(Vec::new()));
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: ran.clone(),
        held: None,
        files: files.clone(),
        ended: ended.clone(),
    });
    let actions = with_permission_questions(Actions::new(policy, places, effects));
    let judgement = actions.judgement();
    let actions = Arc::new(Mutex::new(actions));
    let rules = Arc::new(Mutex::new(Vec::new()));
    let saved = rules.clone();
    let save_rule: SaveRule = Box::new(move |rule: &Rule| saved.lock().unwrap().push(rule.text()));
    let log = FileLog::default();
    let conversation = conversation
        .with_actions(actions, save_rule)
        .with_files(Box::new(MemoryFiles {
            log: log.clone(),
            files: disk,
            refused,
        }));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    let record = ToolRecord {
        provider,
        judgement,
        ran,
        rules,
        files,
        ended,
    };
    (shell, record, log)
}

/// The last rows of the screen, as many as `rows` has, and nothing but blank rows between them
/// and the header.
fn assert_panel(shell: &Shell, rows: &[String]) {
    let screen = shell.screen();
    let top = HEIGHT - rows.len();
    assert_eq!(screen[top..], *rows, "{screen:#?}");
    assert_eq!(screen[top - 1], "", "{screen:#?}");
}

fn strings(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| (*row).to_owned()).collect()
}

/// A list tab's rows: its description, the search row, the items with the marker on `focus`,
/// and `footer`.
fn list_tab(
    description: &str,
    search: &str,
    items: &[&str],
    focus: usize,
    footer: &str,
) -> Vec<String> {
    let mut rows = vec![
        overline(),
        TABS.to_owned(),
        String::new(),
        format!("  {description}"),
        String::new(),
        format!("  ⌕ {search}"),
        String::new(),
    ];
    for (index, item) in items.iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!("  {marker} {item}"));
    }
    rows.extend([String::new(), footer.to_owned()]);
    rows
}

const ALLOW: &str = "Ryuzi won't ask before using allowed tools.";
const ASK: &str = "Ryuzi will always ask for confirmation before using these tools.";
const DENY: &str = "Ryuzi will always reject requests to use denied tools.";
const WORKSPACE: &str =
    "Ryuzi can read files in the workspace, and make edits when auto-accept edits is on.";

fn workspace_tab(extra: &[&str], focus: Option<usize>, footer: &str) -> Vec<String> {
    let mut rows = strings(&[
        "",
        TABS,
        "",
        &format!("  {WORKSPACE}"),
        "",
        &format!("  Started in:  {}", fixture_path!("ws")),
        "",
    ]);
    rows[0] = overline();
    let items = std::iter::once("Add directory…").chain(extra.iter().copied());
    for (index, item) in items.enumerate() {
        let marker = if focus.unwrap_or(0) == index {
            '❯'
        } else {
            ' '
        };
        rows.push(format!("  {marker} {item}"));
    }
    rows.extend([String::new(), footer.to_owned()]);
    rows
}

fn typed(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

#[test]
fn windows_terminal_return_leaves_rule_search() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    for input in keys::Parser::default().push("echo cli\x1b[127;5u\x1b[13;3u") {
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    let rows = shell.screen();
    assert!(rows.iter().any(|row| row.trim() == "⌕ echo"));
    assert!(rows[39].contains("Enter to select"));
}

/// permissions-panel-120x40's allowTab: the panel opens on Allow with every source's rules sorted
/// by text and the active tab in inverse video; without auto mode the tab row has no Auto mode tab
/// and Allow reads the comparator's description for that state. Esc closes it with no transcript
/// line and sends nothing.
#[test]
fn the_permissions_panel_opens_on_allow_with_the_sorted_rules_and_no_auto_mode_tab() {
    let mut boot = Boot::default();
    let (mut shell, record, log) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    let items = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    let allow = list_tab(ALLOW, "type to search", &items, 0, SEARCH_FOOTER);
    assert_eq!(allow.len(), 14, "rows 26 to 39");
    assert_panel(&shell, &allow);
    let tab: Vec<(usize, usize)> = (33..40).map(|column| (27, column)).collect();
    assert_eq!(shell.inverse(), tab, "' Allow ' in inverse video");
    shell.key(Key::Esc);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert!(shell.transcript.is_empty(), "{:?}", shell.transcript);
    assert_eq!(shell.screen()[37], "❯\u{a0}");
    assert!(record.provider.requests().is_empty());
    assert!(log.lock().unwrap().is_empty());
}

/// Tab and Right go to the next tab, Left to the previous one, and both wrap: Ask, Deny (no
/// PowerShell entry, which needs a PowerShell tool), Workspace, Recently blocked, Allow.
#[test]
fn the_permissions_tabs_cycle_and_wrap() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Tab);
    let ask = [
        "Add a new rule…",
        "Bash(echo local-ask)",
        "Bash(echo project-ask)",
        "Bash(echo user-ask)",
    ];
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 0, SEARCH_FOOTER),
    );
    let tab: Vec<(usize, usize)> = (41..46).map(|column| (28, column)).collect();
    assert_eq!(shell.inverse(), tab, "' Ask '");
    shell.key(Key::Right);
    let deny = [
        "Add a new rule…",
        "Bash(echo cli-deny)",
        "Bash(echo local-deny)",
        "Bash(echo project-deny)",
        "Bash(echo user-deny)",
    ];
    assert_panel(
        &shell,
        &list_tab(DENY, "type to search", &deny, 0, SEARCH_FOOTER),
    );
    shell.key(Key::Right);
    let footer = "  ↓ to navigate · ←/→ to switch · Esc to close";
    assert_panel(&shell, &workspace_tab(&[], None, footer));
    shell.key(Key::Right);
    let recent = strings(&[
        "",
        TABS,
        "",
        "  No recent blocks. Commands auto mode blocks will appear here.",
        "",
        "  ←/→ to switch · Esc to close",
    ]);
    let recent = [vec![overline()], recent[1..].to_vec()].concat();
    assert_panel(&shell, &recent);
    let tab: Vec<(usize, usize)> = (14..32).map(|column| (35, column)).collect();
    assert_eq!(shell.inverse(), tab, "' Recently blocked '");
    shell.key(Key::Right);
    assert_eq!(shell.screen()[29], format!("  {ALLOW}"));
    shell.key(Key::Left);
    assert_panel(&shell, &recent);
    shell.key(Key::Left);
    assert_panel(&shell, &workspace_tab(&[], None, footer));
}

/// Evidence aee0dd99-94c1-454d-9b45-46b9230430c2, c-tabs (allow-right, a-add, ask-tab, k-add,
/// deny-tab, d-add): Right from Recently blocked opens Allow with its search field focused; once
/// the list has focus, Right and Tab keep it on the next tab, on 'Add a new rule…', so the next
/// Down marks the first rule. Leaving Recently blocked returns the focus to the field.
#[test]
fn switching_tabs_keeps_the_list_focused_except_from_recently_blocked() {
    let mut boot = Boot::default();
    let launch_free = (Launch::default(), seeded().1);
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), launch_free, Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Left);
    shell.key(Key::Right);
    let allow = [
        "Add a new rule…",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &allow, 0, SEARCH_FOOTER),
    );
    shell.key(Key::Down);
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &allow, 0, LIST_FOOTER),
    );
    shell.key(Key::Right);
    let ask = [
        "Add a new rule…",
        "Bash(echo local-ask)",
        "Bash(echo project-ask)",
        "Bash(echo user-ask)",
    ];
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 0, LIST_FOOTER),
    );
    shell.key(Key::Down);
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 1, LIST_FOOTER),
    );
    shell.key(Key::Tab);
    let deny = [
        "Add a new rule…",
        "Bash(echo local-deny)",
        "Bash(echo project-deny)",
        "Bash(echo user-deny)",
    ];
    assert_panel(
        &shell,
        &list_tab(DENY, "type to search", &deny, 0, LIST_FOOTER),
    );
    shell.key(Key::Down);
    assert_panel(
        &shell,
        &list_tab(DENY, "type to search", &deny, 1, LIST_FOOTER),
    );
    for _ in 0..3 {
        shell.key(Key::Right);
    }
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &allow, 0, SEARCH_FOOTER),
    );
}

/// The rules of a tab are sorted by their text in lower case, as the comparator compares them
/// (static reading of its bundle, chunk-tghfrfc6.js): 'Bash(echo apple)' before
/// 'Bash(echo Zed)'.
#[test]
fn the_rules_sort_by_their_text_in_lower_case() {
    let mut boot = Boot::default();
    let user = SourceSettings {
        allow: vec![
            rule("Read"),
            rule("Bash(echo Zed)"),
            rule("Bash(echo apple)"),
        ],
        ..SourceSettings::default()
    };
    let rules = (Launch::default(), vec![(Source::User, user)]);
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), rules, Vec::new(), None);
    shell.enter("/permissions");
    let items = [
        "Add a new rule…",
        "Bash(echo apple)",
        "Bash(echo Zed)",
        "Read",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, SEARCH_FOOTER),
    );
}

/// The rule form after its field: `error`'s rows, or the example row without one.
fn rule_form(kind: &str, input: &str, error: &[&str]) -> Vec<String> {
    let mut rows = vec![
        overline(),
        format!("  Add {kind} permission rule"),
        String::new(),
        "  Permission rules are a tool name, optionally followed by a specifier in parentheses."
            .to_owned(),
        String::new(),
        "  Rule".to_owned(),
        format!("  > {input}").trim_end().to_owned(),
    ];
    match error {
        [] => rows.push("  e.g., WebFetch or Bash(ls *)".to_owned()),
        error => rows.extend(strings(error)),
    }
    rows.extend(strings(&["", "  Enter to continue · Esc to cancel"]));
    rows
}

/// The rule form refuses what is not a rule under its field, in the comparator's words (static
/// reading of its bundle, chunk-1xv6egbk.js, chunk-tghfrfc6.js and chunk-w5hzhzjk.js; only the
/// malformed rule is measured): an empty rule, empty parentheses, a tool name in lower case and
/// an empty prefix before ':*'. A key that changes the text clears the error, and an allow rule
/// of a file tool may give empty parentheses.
#[test]
fn the_rule_form_refuses_empty_rules_parentheses_lower_case_and_empty_prefixes() {
    let mut boot = Boot::default();
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_panel(&shell, &rule_form("allow", "", &["  ✘ Rule is required"]));
    let cases: [(&str, &[&str]); 5] = [
        (
            "Bash()",
            &[
                "  ✘ Empty parentheses.",
                "    Either specify a pattern or use just \"Bash\" without parentheses",
            ],
        ),
        (
            "()",
            &[
                "  ✘ Empty parentheses with no tool name.",
                "    Specify a tool name before the parentheses",
            ],
        ),
        (
            "bash",
            &[
                "  ✘ Tool names must start with uppercase.",
                "    Use \"Bash\"",
            ],
        ),
        (
            "bash(ls)",
            &[
                "  ✘ Tool names must start with uppercase.",
                "    Use a rule like Bash(ls *) or Edit(src/**)",
            ],
        ),
        (
            "Bash(:*)",
            &[
                "  ✘ Prefix cannot be empty before :*.",
                "    Specify a command prefix before :*",
            ],
        ),
    ];
    for (input, error) in cases {
        typed(&mut shell, input);
        shell.key(Key::Enter);
        assert_panel(&shell, &rule_form("allow", input, error));
        for _ in input.chars() {
            shell.key(Key::Backspace);
        }
        assert_panel(&shell, &rule_form("allow", "", &[]));
    }
    typed(&mut shell, "Read()");
    shell.key(Key::Enter);
    let screen = shell.screen();
    assert!(
        screen.contains(&"  Where should this rule be saved?".to_owned())
            && screen.contains(&"    Read".to_owned()),
        "{screen:#?}"
    );
    shell.key(Key::Esc);
    assert!(log.lock().unwrap().is_empty());
}

/// A change the settings file does not take still applies to the Session, and the result rows
/// warn that it was not saved, naming the file under '~' (static reading of the comparator's
/// bundle, chunk-jr8btpsj.js; its words measured in differential evidence
/// 2adb76b0-bfb7-4a88-8dd0-b9692f18c668, c-notsaved); /add-dir's remembered folder that the local
/// file does not take is added for the Session, with the comparator's words for it
/// (chunk-bj73c309.js).
#[test]
#[cfg(windows)]
fn a_change_the_settings_file_refuses_still_applies_and_warns() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_p27_000003", "echo added", "Print a word")],
        text("Done."),
    ];
    let refused = vec![Source::Local];
    let home = Some(PathBuf::from(r"D:\p"));
    let (mut shell, record, log) = refusing_shell(
        &mut boot,
        turns,
        seeded(),
        extra_files(),
        None,
        refused,
        home,
    );
    shell.enter("/permissions");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    typed(&mut shell, "Bash(echo added)");
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    let warning = r"⚠ Couldn't save this change to ~\ws\.ryuzi\settings.local.json, so it may stop applying when settings change or Ryuzi restarts. Check that the file holds valid JSON and that you can write to it and its folder, then restart Ryuzi and make the change again.";
    assert_eq!(
        shell.transcript,
        [Entry::Submitted {
            line: "/permissions".into(),
            result: vec!["Added allow rule Bash(echo added)".into(), warning.into()],
        }]
    );
    assert!(log.lock().unwrap().is_empty());
    shell.prompt("Print it.");
    assert_eq!(
        record.ran(),
        ["echo added"],
        "the rule applies all the same"
    );

    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            r"/add-dir D:\p\extraA",
            r"Added D:\p\extraA as a working directory. Couldn't save it to local settings: Access is denied. (os error 5)"
        ))
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
}

/// Standards review of c281ae5: /permissions and /add-dir opened while a Turn's call waits for an
/// answer show and change the Session's policy and folders at once, though the Turn holds its
/// Actions until it ends. The call's prompt opens once each closes. A lock held across the wait
/// would block a key for good, so a watchdog ends the run then.
#[test]
#[cfg(windows)]
fn the_panel_and_add_dir_work_while_a_turns_call_waits_for_an_answer() {
    let _watchdog = watchdog(
        "the_panel_and_add_dir_work_while_a_turns_call_waits_for_an_answer",
        Duration::from_secs(120),
    );
    let mut boot = Boot::default();
    let ping = |id| bash_call(id, "ping -n 1 127.0.0.1", "Ping the loopback address once");
    let turns = vec![
        vec![ping("toolu_p27_000006")],
        text("Done."),
        vec![ping("toolu_p27_000007")],
        text("Again."),
    ];
    let (mut shell, record, log) = panel_shell(&mut boot, turns, seeded(), extra_files(), None);
    let asking = |shell: &Shell| {
        let rows = shell
            .conversation
            .group(Instant::now(), WIDTH, shell.transcript.last());
        rows.is_some_and(|rows| rows[0].ends_with("Pinging the loopback address once"))
    };
    let prompt_open = |shell: &Shell| {
        let rows = shell.conversation.panel(WIDTH).unwrap_or_default();
        rows.iter().any(|row| row == " Bash command")
    };

    shell.enter("Ping it.");
    shell.enter("/permissions");
    shell.wait(asking);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    typed(&mut shell, "Bash(echo panel)");
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    let items = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo panel)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, LIST_FOOTER),
    );
    assert_eq!(*log.lock().unwrap(), ["add Local allow Bash(echo panel)"]);
    shell.key(Key::Esc);
    shell.wait(prompt_open);
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());

    shell.enter("Ping again.");
    shell.enter(r"/add-dir D:\p\extraA");
    shell.wait(asking);
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 0));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_eq!(
        shell.conversation.places().unwrap().working,
        [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraA")]
    );
    shell.wait(prompt_open);
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["ping -n 1 127.0.0.1", "ping -n 1 127.0.0.1"]);
}

/// add-ask-user and add-allow: Down focuses the list, Enter on 'Add a new rule…' opens the form,
/// a valid rule asks where to save it, and Enter saves it there and in the Session's rules at
/// once: the list shows it in its sorted place with focus on 'Add a new rule…', and a call it
/// allows runs without asking. Closing the panel leaves the command and one row per change.
#[test]
fn a_rule_added_in_the_panel_is_saved_where_chosen_and_applies_at_once() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_p27_000001", "echo added", "Print a word")],
        text("Done."),
    ];
    let (mut shell, record, log) = panel_shell(&mut boot, turns, seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Down);
    let items = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, LIST_FOOTER),
    );
    shell.key(Key::Enter);
    let form = |input: &str| {
        let mut rows = strings(&[
            "",
            "  Add allow permission rule",
            "",
            "  Permission rules are a tool name, optionally followed by a specifier in parentheses.",
            "",
            "  Rule",
            format!("  > {input}").trim_end(),
            "  e.g., WebFetch or Bash(ls *)",
            "",
            "  Enter to continue · Esc to cancel",
        ]);
        rows[0] = overline();
        rows
    };
    assert_panel(&shell, &form(""));
    typed(&mut shell, "Bash(echo added)");
    assert_panel(&shell, &form("Bash(echo added)"));
    shell.key(Key::Enter);
    let destination = |focus: usize| {
        let mut rows = strings(&[
            "",
            "  Add allow permission rule",
            "",
            "    Bash(echo added)",
            "    The Bash command echo added",
            "",
            "  Where should this rule be saved?",
        ]);
        rows[0] = overline();
        let choices = [
            r"1. Project settings (local)  Saved in .ryuzi\settings.local.json",
            r"2. Project settings          Checked in at .ryuzi\settings.json",
            "3. User settings             Saved in ~/.ryuzi/settings.json",
        ];
        for (index, choice) in choices.iter().enumerate() {
            let marker = if index == focus { '❯' } else { ' ' };
            rows.push(format!("  {marker} {choice}"));
        }
        rows.extend([
            String::new(),
            "  ↑/↓ to navigate · Enter to select · Esc to cancel".to_owned(),
        ]);
        rows
    };
    assert_panel(&shell, &destination(0));
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert_panel(&shell, &destination(2));
    shell.key(Key::Enter);
    assert_eq!(*log.lock().unwrap(), ["add User allow Bash(echo added)"]);
    let items = [
        "Add a new rule…",
        "Bash(echo added)",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, LIST_FOOTER),
    );
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [result("/permissions", "Added allow rule Bash(echo added)")]
    );
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ /permissions");
    assert_eq!(screen[7], "  ⎿ \u{a0}Added allow rule Bash(echo added)");
    assert!(
        record.provider.requests().is_empty(),
        "the panel sends nothing"
    );

    shell.prompt("Print it.");
    assert_eq!(record.ran(), ["echo added"], "the new rule allows it");
}

/// Both warning cases add the same allow rule to project local settings.
fn assert_allow_receipt(user: SourceSettings, warning: Option<&str>) {
    let mut boot = Boot::default();
    let rules = (Launch::default(), vec![(Source::User, user)]);
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), rules, Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    typed(&mut shell, "Bash(echo c09)");
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    assert_eq!(*log.lock().unwrap(), ["add Local allow Bash(echo c09)"]);

    let Some(name) = warning else {
        assert_eq!(
            shell.transcript,
            [result("/permissions", "Added allow rule Bash(echo c09)")]
        );
        return;
    };
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/settings/permissions-panel-flows-120x40.json"
    ))
    .unwrap();
    let screen = shell.screen();
    let rows = &fixture["screens"][name]["rows"];
    // Without the auto mode notice, the command is on row 6 instead of row 10.
    assert_eq!(screen[6], rows["10"]);
    assert_eq!(screen[7], rows["11"]);
    assert_eq!(screen[8], rows["12"]);
    assert_eq!(screen[9], rows["13"]);
    assert_eq!(screen[10], rows["14"]);
    if let Some(last) = rows.get("15") {
        assert_eq!(screen[11], *last);
    }
}

#[test]
fn mcp_allow_rejects_all_servers() {
    for text in ["mcp__*", "mcp__*__*"] {
        let mut boot = Boot::default();
        let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
        shell.enter("/permissions");
        shell.key(Key::Down);
        shell.key(Key::Enter);
        typed(&mut shell, text);
        shell.key(Key::Enter);
        let screen = shell.screen().join("\n");
        assert!(screen.contains("✘ Malformed Tool(content) rule."));
        assert!(log.lock().unwrap().is_empty());
    }
}

#[test]
fn mcp_allow_warns_about_server_rules() {
    for (deny, ask, warning) in [
        ("mcp__peer", "mcp__*", "Blocked by \"mcp__peer\" deny rule"),
        (
            "mcp__peer_x",
            "mcp__peer__*",
            "Shadowed by \"mcp__peer__*\" ask rule",
        ),
    ] {
        let user = SourceSettings {
            deny: vec![rule(deny)],
            ask: vec![rule(ask)],
            ..SourceSettings::default()
        };
        let mut boot = Boot::default();
        let rules = (Launch::default(), vec![(Source::User, user)]);
        let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), rules, Vec::new(), None);
        shell.enter("/permissions");
        shell.key(Key::Down);
        shell.key(Key::Enter);
        typed(&mut shell, "mcp__peer__echo");
        shell.key(Key::Enter);
        shell.key(Key::Enter);
        shell.key(Key::Esc);
        let screen = shell.screen().join("\n");
        assert!(screen.contains(warning), "{screen}");
    }
}

#[test]
fn allow_receipt_blocked_by_bare_deny() {
    let user = SourceSettings {
        deny: vec![rule("Bash")],
        ..SourceSettings::default()
    };
    assert_allow_receipt(user, Some("warningBlocked"));
}

#[test]
fn allow_receipt_shadowed_by_bare_ask() {
    let user = SourceSettings {
        ask: vec![rule("Bash")],
        ..SourceSettings::default()
    };
    assert_allow_receipt(user, Some("warningShadowed"));
}

#[test]
fn allow_receipt_without_a_bare_rule_has_no_warning() {
    let user = SourceSettings {
        deny: vec![rule("Bash(echo c09)")],
        ask: vec![rule("Bash(echo *)")],
        ..SourceSettings::default()
    };
    assert_allow_receipt(user, None);
}

/// add-invalid: an unclosed parenthesis is refused under the field and nothing is saved; Esc
/// returns to the list with the list focused.
#[test]
fn a_malformed_rule_is_refused_and_esc_returns_to_the_list() {
    let mut boot = Boot::default();
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    typed(&mut shell, "Bash(");
    shell.key(Key::Enter);
    let mut rows = strings(&[
        "",
        "  Add allow permission rule",
        "",
        "  Permission rules are a tool name, optionally followed by a specifier in parentheses.",
        "",
        "  Rule",
        "  > Bash(",
        "  ✘ Malformed Tool(content) rule.",
        "    Rules take the form Tool or Tool(content) and must end at the closing \")\"; parentheses inside the content are",
        "    literal",
        "",
        "  Enter to continue · Esc to cancel",
    ]);
    rows[0] = overline();
    assert_panel(&shell, &rows);
    shell.key(Key::Esc);
    let items = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, LIST_FOOTER),
    );
    assert!(log.lock().unwrap().is_empty());
    shell.key(Key::Esc);
    assert!(shell.transcript.is_empty());
}

/// delete-project-ask and the command-line rule: Enter on a rule asks with its source, focus on
/// 'No, cancel'; Yes removes it from its file, or from the Session alone for a command-line rule,
/// and focus moves to the rule now in its place; Esc in the dialog returns to 'Add a new rule…'.
#[test]
#[ignore = "open item, ticket 41 (wave 10 consolidation): P24's read-free rule runs 'echo cli-allow' \
            without a rule (fixtures/authorization/bash-process-control-print.json), so the Turn \
            after the deletion runs it instead of asking"]
fn a_rule_deleted_in_the_panel_leaves_its_file_and_the_session() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call(
            "toolu_p27_000002",
            "echo cli-allow",
            "Print a word",
        )],
        text("Done."),
    ];
    let (mut shell, record, log) = panel_shell(&mut boot, turns, seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Right);
    for _ in 0..3 {
        shell.key(Key::Down);
    }
    let ask = [
        "Add a new rule…",
        "Bash(echo local-ask)",
        "Bash(echo project-ask)",
        "Bash(echo user-ask)",
    ];
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 2, LIST_FOOTER),
    );
    shell.key(Key::Enter);
    let dialog = |kind: &str, rule: &str, command: &str, source: &str, yes: bool| {
        let marker = |on: bool| if on { '❯' } else { ' ' };
        let mut rows = strings(&[
            "",
            &format!("  Delete {kind} rule?"),
            "",
            &format!("    {rule}"),
            &format!("    The Bash command {command}"),
            &format!("    {source}"),
            "",
            "  Ryuzi stops applying this rule.",
            "",
            &format!("  {} Yes, delete", marker(yes)),
            &format!("  {} No, cancel", marker(!yes)),
            "",
            "  Enter to confirm · Esc to cancel",
        ]);
        rows[0] = overline();
        rows
    };
    let project = |yes| {
        dialog(
            "ask",
            "Bash(echo project-ask)",
            "echo project-ask",
            "From shared project settings",
            yes,
        )
    };
    assert_panel(&shell, &project(false));
    shell.key(Key::Up);
    assert_panel(&shell, &project(true));
    shell.key(Key::Enter);
    assert_eq!(
        *log.lock().unwrap(),
        ["delete Project ask Bash(echo project-ask)"]
    );
    let ask = [
        "Add a new rule…",
        "Bash(echo local-ask)",
        "Bash(echo user-ask)",
    ];
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 2, LIST_FOOTER),
    );
    // Esc in the dialog returns focus to 'Add a new rule…'.
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 0, LIST_FOOTER),
    );

    // Left keeps the list focused, on 'Add a new rule…', so the next Down marks the first rule
    // (evidence aee0dd99-94c1-454d-9b45-46b9230430c2, c-tabs, delete-a).
    shell.key(Key::Left);
    let allow = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &allow, 0, LIST_FOOTER),
    );
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let cli = |yes| {
        dialog(
            "allow",
            "Bash(echo cli-allow)",
            "echo cli-allow",
            "From CLI argument",
            yes,
        )
    };
    assert_panel(&shell, &cli(false));
    shell.key(Key::Up);
    shell.key(Key::Enter);
    assert_eq!(
        log.lock().unwrap().len(),
        1,
        "a command-line rule is in no file"
    );
    let allow = [
        "Add a new rule…",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &allow, 1, LIST_FOOTER),
    );
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [Entry::Submitted {
            line: "/permissions".into(),
            result: vec![
                "Deleted ask rule Bash(echo project-ask)".into(),
                "Deleted allow rule Bash(echo cli-allow)".into(),
            ],
        }]
    );

    shell.enter("Print it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert!(
        record.ran().is_empty(),
        "the deleted rule no longer allows it"
    );
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
}

/// search: typing filters the tab's rules without 'Add a new rule…'; Esc with text clears it and
/// keeps the focused rule; the first Down focuses the list, '/' returns to the field, Down from
/// the field focuses the first result, and Esc in the list closes the panel with no transcript
/// line.
#[test]
fn the_panel_search_filters_clears_and_returns() {
    let mut boot = Boot::default();
    let launch_free = (Launch::default(), seeded().1);
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), launch_free, Vec::new(), None);
    shell.enter("/permissions");
    let all = [
        "Add a new rule…",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &all, 0, SEARCH_FOOTER),
    );
    typed(&mut shell, "project");
    let clear = "  ↓ to navigate · Esc to clear";
    assert_panel(
        &shell,
        &list_tab(ALLOW, "project", &["Bash(echo project-allow)"], 0, clear),
    );
    shell.key(Key::Esc);
    let back = "  ↓ to navigate · Esc to go back";
    assert_panel(&shell, &list_tab(ALLOW, "type to search", &all, 2, back));
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &all, 3, LIST_FOOTER),
    );
    shell.key(Key::Char('/'));
    assert_panel(&shell, &list_tab(ALLOW, "type to search", &all, 3, back));
    typed(&mut shell, "local");
    let local = ["Bash(echo local-allow)"];
    assert_panel(&shell, &list_tab(ALLOW, "local", &local, 0, clear));
    shell.key(Key::Down);
    let found = "  ←/→ to switch · / to search · Enter to select · Esc to close";
    assert_panel(&shell, &list_tab(ALLOW, "local", &local, 0, found));
    shell.key(Key::Esc);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert!(shell.transcript.is_empty());
}

/// Evidence 2536c73b-9e09-4414-b880-6b397057026d: a search no rule matches says so above 'Esc to
/// clear'; the search field draws its cursor cell after the typed text while it takes text, and
/// the rule form after its input, also once the rule is refused.
#[test]
fn a_search_without_a_match_says_so_and_the_fields_draw_their_cursor() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    let tab =
        |row: usize| -> Vec<(usize, usize)> { (33..40).map(|column| (row, column)).collect() };
    assert_eq!(
        shell.inverse(),
        tab(27),
        "no cursor before the field takes text"
    );
    typed(&mut shell, "zz");
    let mut rows = list_tab(ALLOW, "zz", &[], 0, "  Esc to clear");
    rows.insert(7, "  No rules match \"zz\"".to_owned());
    assert_panel(&shell, &rows);
    let mut cells = tab(31);
    cells.push((35, 6));
    assert_eq!(shell.inverse(), cells);
    shell.key(Key::Esc);
    let mut cells = tab(27);
    cells.push((31, 4));
    assert_eq!(shell.inverse(), cells, "the cleared field still takes text");
    shell.key(Key::Esc);
    shell.key(Key::Enter);
    typed(&mut shell, "Bash(x");
    assert_eq!(shell.inverse(), [(36, 10)]);
    shell.key(Key::Enter);
    assert_eq!(shell.inverse(), [(34, 10)]);
}

/// permissions-panel-flows-120x40.json (workspaceAddTyped) and
/// add-dir-120x40-and-print.json (noArgumentTyped) both put the match on row 37.
#[cfg(windows)]
fn assert_extra_a_completion(shell: &Shell) {
    let mut rows = strings(&[
        "",
        "  Add directory to workspace",
        "",
        "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on.",
        "",
        "  Directory path",
        r"  > D:\p\extraA",
        "  ❯ extraA/   directory",
        "",
        "  ↑/↓ to navigate · Tab to complete · Enter to add · Esc to cancel",
    ]);
    rows[0] = overline();
    assert_panel(shell, &rows);
}

/// chunk-edc31d1t.js (sTn): Enter checks the typed path. Tab takes the selected
/// directory, clears an error and starts completion inside it.
#[test]
#[cfg(windows)]
fn directory_completion_wraps_and_tab_does_not_add_the_selection() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter("/add-dir");
    typed(&mut shell, "../Ex");
    assert_eq!(
        shell.rows(35, 37),
        [
            "  > ../Ex",
            "  ❯ extraA/   directory",
            "    extraB/   directory"
        ]
    );
    shell.key(Key::Up);
    assert_eq!(shell.screen()[37], "  ❯ extraB/   directory");
    shell.key(Key::Down);
    assert_eq!(shell.screen()[36], "  ❯ extraA/   directory");
    shell.key(Key::CtrlP);
    shell.key(Key::Enter);
    assert_eq!(shell.screen()[35], r"  ✘ Path D:\p\Ex was not found.");
    assert_eq!(shell.screen()[37], "  ❯ extraB/   directory");
    shell.key(Key::Tab);
    assert_eq!(
        shell.rows(37, 39),
        [r"  > D:\p\extraB/", "", "  Enter to add · Esc to cancel"]
    );
    shell.key(Key::Enter);
    assert_panel(&shell, &trust_question(r"D:\p\extraB", 0));
    shell.key(Key::Esc);
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    assert!(log.lock().unwrap().is_empty());
}

/// chunk-7efwbsvy.js (fCr, ZRo): only visible directories, in scan order, at most ten.
#[test]
#[cfg(windows)]
fn directory_completion_filters_home_and_refreshes_after_an_edit() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let mut files = extra_files();
    files.push((PathBuf::from(r"D:\p\.hidden\f"), vec![]));
    for i in 0..9 {
        files.push((PathBuf::from(format!(r"D:\p\dir{i}\f")), vec![]));
    }
    let (mut shell, _, _) = refusing_shell(
        &mut boot,
        Vec::new(),
        none,
        files,
        None,
        Vec::new(),
        Some(PathBuf::from(r"D:\p")),
    );
    shell.enter("/permissions");
    for _ in 0..3 {
        shell.key(Key::Right);
    }
    shell.key(Key::Down);
    shell.key(Key::Enter);
    typed(&mut shell, "~/");
    assert_eq!(shell.screen()[27], "  > ~/");
    assert_eq!(shell.screen()[28], "  ❯ extraA/   directory");
    assert_eq!(shell.screen()[37], "    dir7/     directory");
    shell.key(Key::CtrlN);
    assert_eq!(shell.screen()[29], "  ❯ extraB/   directory");
    typed(&mut shell, "dir8x");
    assert_eq!(shell.screen()[39], "  Enter to add · Esc to cancel");
    shell.key(Key::Backspace);
    assert_eq!(shell.screen()[37], "  ❯ dir8/   directory");
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[37], r"  > D:\p\dir8/");
    shell.key(Key::Esc);
    assert_eq!(shell.screen()[37], "  ❯ Add directory…");
    shell.key(Key::Enter);
    // chunk-2mqctdsf.js (pat, Rq) also expands Windows drive paths for completion.
    typed(&mut shell, "/d/p/extraA");
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[37], r"  > D:\p\extraA/");
}

#[test]
fn directory_completion_can_descend_into_an_empty_folder_on_disk() {
    let scratch = Scratch::new("directory-completion");
    let root = &scratch.0;
    std::fs::create_dir_all(root.join("parent/empty")).unwrap();
    std::fs::create_dir(root.join("parent/.hidden")).unwrap();
    std::fs::write(root.join("parent/file"), []).unwrap();
    let places = Places {
        working: vec![root.clone()],
        home: None,
    };
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell_in(&mut boot, vec![], Policy::default(), None, places, vec![]);
    shell.conversation = shell
        .conversation
        .with_files(Box::new(SettingsFiles(root.clone())));
    shell.enter("/add-dir");
    typed(&mut shell, "par");
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[37], "  ❯ empty/   directory");
    shell.key(Key::Tab);
    let empty = root.join("parent").join("empty");
    assert_eq!(shell.screen()[37], format!("  > {}/", empty.display()));
    assert_eq!(shell.screen()[39], "  Enter to add · Esc to cancel");
}

#[test]
#[cfg(windows)]
fn dialog_cancellation_leaves_the_added_directory_in_place() {
    let mut boot = Boot::default();
    let files = vec![(PathBuf::from(r"D:\p\extraA\a.txt"), b"alpha\n".to_vec())];
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), seeded(), files, None);
    shell.enter("/permissions");
    for key in [Key::Right, Key::Right, Key::Right, Key::Down, Key::Enter] {
        shell.key(key);
    }
    typed(&mut shell, r"D:\p\extraA");
    for key in [Key::Enter, Key::Down, Key::Enter, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert!(shell
        .screen()
        .contains(&"  Remove directory from workspace?".into()));
    shell.key(Key::CtrlC);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to cancel");
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Add directory…")));
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
}

/// workspace-add-remove: 'Add directory…' takes a path, the trust question asks about the folder,
/// and Yes adds it for the Session only; Enter on it asks to remove it, and Yes removes it again.
/// No file changes, and the transcript holds a row for each change.
#[test]
#[cfg(windows)]
fn the_workspace_tab_adds_and_removes_a_folder_for_the_session() {
    let mut boot = Boot::default();
    let files = vec![(PathBuf::from(r"D:\p\extraA\a.txt"), b"alpha\n".to_vec())];
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), seeded(), files, None);
    shell.enter("/permissions");
    for _ in 0..3 {
        shell.key(Key::Right);
    }
    shell.key(Key::Down);
    let focused = "  ←/→ to switch · Enter to select · Esc to close";
    assert_panel(&shell, &workspace_tab(&[], Some(0), focused));
    shell.key(Key::Enter);
    let form = |input: &str| {
        let mut rows = strings(&[
            "",
            "  Add directory to workspace",
            "",
            "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on.",
            "",
            "  Directory path",
            &format!("  > {input}"),
            "",
            "  Enter to add · Esc to cancel",
        ]);
        rows[0] = overline();
        rows
    };
    assert_panel(&shell, &form("../other-project"));
    typed(&mut shell, r"D:\p\extraA");
    assert_extra_a_completion(&shell);
    shell.key(Key::Enter);
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 0));
    shell.key(Key::Down);
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 1));
    shell.key(Key::Enter);
    let list = "  ↑/↓ to navigate · ←/→ to switch · Enter to select · Esc to close";
    assert_panel(&shell, &workspace_tab(&[r"D:\p\extraA"], Some(0), list));
    assert_eq!(
        shell.conversation.places().unwrap().working,
        [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraA")]
    );
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let mut remove = strings(&[
        "",
        "  Remove directory from workspace?",
        "",
        r"    D:\p\extraA",
        "",
        "  Ryuzi will no longer have access to files in this directory.",
        "",
        "    Yes, remove",
        "  ❯ No, cancel",
        "",
        "  Enter to confirm · Esc to cancel",
    ]);
    remove[0] = overline();
    assert_panel(&shell, &remove);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    assert_panel(&shell, &workspace_tab(&[], Some(0), focused));
    assert_eq!(
        shell.conversation.places().unwrap().working,
        [PathBuf::from(r"D:\p\ws")]
    );
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [Entry::Submitted {
            line: "/permissions".into(),
            result: vec![
                r"Added directory D:\p\extraA to workspace for this session".into(),
                r"Removed directory D:\p\extraA from workspace".into(),
            ],
        }]
    );
    assert!(log.lock().unwrap().is_empty(), "no file changes");
}

/// The add-directory trust question in the panel's layout, `focus` 0 on 'No, leave it out'.
#[cfg(windows)]
fn trust_question(folder: &str, focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    let mut rows = vec![
        overline(),
        "   Adding a new directory:".to_owned(),
        String::new(),
        format!("   {folder}"),
        String::new(),
        "   This session hasn't worked here before. Is this a directory you created or one you trust?"
            .to_owned(),
    ];
    let paragraph =
        "Ryuzi'll be able to read, edit, and execute files here. Its skills, commands, and \
                     agents load and can run commands, and so can the git settings of its \
                     repository. Your answer holds for this session. Starting Ryuzi in this \
                     directory and trusting it there lasts, and covers its whole repository or \
                     everything below it.";
    rows.extend(
        wrap::words(paragraph, WIDTH - 6)
            .into_iter()
            .map(|row| format!("   {row}")),
    );
    rows.extend([
        String::new(),
        "   Security guide".to_owned(),
        String::new(),
        format!("   {} No, leave it out", marker(0)),
        format!("   {} Yes, add it", marker(1)),
        String::new(),
        "   Enter to confirm · Esc to cancel".to_owned(),
    ]);
    rows
}

/// The /add-dir dialog after the trust question, `focus` on a choice from 0.
#[cfg(windows)]
fn add_dir_dialog(folder: &str, focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    let mut rows = vec![
        overline(),
        "  Add directory to workspace".to_owned(),
        String::new(),
        format!("  {folder}"),
        String::new(),
        "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on."
            .to_owned(),
        String::new(),
    ];
    let choices = [
        "Yes, for this session",
        "Yes, and remember this directory",
        "No",
    ];
    for (index, choice) in choices.iter().enumerate() {
        rows.push(format!("  {} {}. {choice}", marker(index), index + 1));
    }
    rows.extend([
        String::new(),
        "  Enter to confirm · Esc to cancel".to_owned(),
    ]);
    rows
}

pub(super) fn extra_files() -> Vec<(PathBuf, Vec<u8>)> {
    vec![
        (
            PathBuf::from(fixture_path!("extraA", "a.txt")),
            b"alpha\n".to_vec(),
        ),
        (
            PathBuf::from(fixture_path!("extraB", "b.txt")),
            b"beta\n".to_vec(),
        ),
        (
            PathBuf::from(fixture_path!("afile.txt")),
            b"file\n".to_vec(),
        ),
    ]
}

/// session-accept-edits' dialog steps: the trust question, then the three choices; choice 1 adds
/// the folder to the Session's working directories and saves nothing.
#[test]
#[cfg(windows)]
fn add_dir_asks_trust_then_adds_the_folder_for_the_session() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, record, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter(r"/add-dir D:\p\extraA");
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 0));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert_panel(&shell, &add_dir_dialog(r"D:\p\extraA", 0));
    shell.key(Key::Enter);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(
        shell.transcript,
        [result(
            r"/add-dir D:\p\extraA",
            r"Added D:\p\extraA as a working directory for this session · /permissions to manage"
        )]
    );
    assert_eq!(
        shell.conversation.places().unwrap().working,
        [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraA")]
    );
    assert!(log.lock().unwrap().is_empty());
    assert!(record.provider.requests().is_empty());
}

/// remember-accept-edits: choice 2 also saves the folder in the local settings file.
#[test]
#[cfg(windows)]
fn add_dir_remembers_the_folder_in_the_local_settings() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Down);
    assert_panel(&shell, &add_dir_dialog(r"D:\p\extraA", 1));
    shell.key(Key::Enter);
    assert_eq!(*log.lock().unwrap(), [r"remember D:\p\extraA"]);
    assert_eq!(
        shell.transcript,
        [result(
            r"/add-dir D:\p\extraA",
            r"Added D:\p\extraA as a working directory and saved to local settings · /permissions to manage"
        )]
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
}

/// errors: a missing path, a file and the working directory each leave one row and change
/// nothing.
#[test]
#[cfg(windows)]
fn add_dir_refuses_a_missing_path_a_file_and_the_working_directory() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter(r"/add-dir D:\p\missing");
    shell.enter(r"/add-dir D:\p\afile.txt");
    shell.enter(r"/add-dir D:\p\ws");
    assert_eq!(
        shell.transcript,
        [
            result(
                r"/add-dir D:\p\missing",
                r"Path D:\p\missing was not found."
            ),
            result(
                r"/add-dir D:\p\afile.txt",
                r"D:\p\afile.txt is not a directory. Did you mean to add the parent directory D:\p?"
            ),
            result(
                r"/add-dir D:\p\ws",
                r"D:\p\ws is already the current working directory."
            ),
        ]
    );
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    assert!(log.lock().unwrap().is_empty());
}

/// Relative paths, the two tilde separators and a bare tilde were measured on 2026-12-14
/// (ticket 41).
#[test]
#[cfg(windows)]
fn add_dir_expands_only_a_bare_tilde_or_tilde_with_a_forward_slash() {
    let mut boot = Boot::default();
    let (mut shell, _, log) = refusing_shell(
        &mut boot,
        Vec::new(),
        (Launch::default(), Vec::new()),
        extra_files(),
        None,
        Vec::new(),
        Some(PathBuf::from(r"D:\p")),
    );
    shell.enter(r"/add-dir ~\extraB");
    assert_eq!(
        shell.transcript,
        [result(
            r"/add-dir ~\extraB",
            r"Path D:\p\ws\~\extraB was not found."
        )]
    );
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    assert!(log.lock().unwrap().is_empty());

    for (entry, folder) in [
        (r"..\extraA", r"D:\p\extraA"),
        ("~/extraB", r"D:\p\extraB"),
        ("~", r"D:\p"),
    ] {
        shell.enter(&format!("/add-dir {entry}"));
        assert_panel(&shell, &trust_question(folder, 0));
        shell.key(Key::Esc);
    }
}

/// A folder already added, or inside a working directory, is refused with the comparator's words
/// (static reading of its bundle, chunk-3q0hzbrw.js). In the bare form a refusal shows under the
/// field, which stays open, until the text changes (chunk-edc31d1t.js; not measured).
#[test]
#[cfg(windows)]
fn add_dir_refuses_a_folder_already_added_or_inside_a_working_directory() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let inner = [
        (PathBuf::from(r"D:\p\ws\sub\s.txt"), b"s\n".to_vec()),
        (PathBuf::from(r"D:\p\extraA\inner\i.txt"), b"i\n".to_vec()),
    ];
    let files = [extra_files(), inner.to_vec()].concat();
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, files, None);
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    shell.transcript.clear();
    shell.enter(r"/add-dir D:\p\extraA");
    shell.enter(r"/add-dir D:\p\ws\sub");
    shell.enter(r"/add-dir D:\p\extraA\inner");
    assert_eq!(
        shell.transcript,
        [
            result(
                r"/add-dir D:\p\extraA",
                r"D:\p\extraA is already added as a working directory."
            ),
            result(
                r"/add-dir D:\p\ws\sub",
                r"D:\p\ws\sub is already accessible within the current working directory D:\p\ws."
            ),
            result(
                r"/add-dir D:\p\extraA\inner",
                r"D:\p\extraA\inner is already accessible within the additional working directory D:\p\extraA."
            ),
        ]
    );

    shell.enter("/add-dir");
    typed(&mut shell, r"D:\p\afile.txt");
    shell.key(Key::Enter);
    let form = |input: &str, error: &[&str]| {
        let mut rows = strings(&[
            "",
            "  Add directory to workspace",
            "",
            "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on.",
            "",
            "  Directory path",
            &format!("  > {input}"),
        ]);
        rows[0] = overline();
        rows.extend(strings(error));
        rows.extend(strings(&["", "  Enter to add · Esc to cancel"]));
        rows
    };
    let refused = [
        r"  ✘ D:\p\afile.txt is not a directory.",
        r"    Did you mean to add the parent directory D:\p?",
    ];
    assert_panel(&shell, &form(r"D:\p\afile.txt", &refused));
    shell.key(Key::Backspace);
    assert_panel(&shell, &form(r"D:\p\afile.tx", &[]));
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/add-dir", "Did not add a working directory."))
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
    assert!(log.lock().unwrap().is_empty());
}

/// A folder /add-dir adds changes how the Session's calls are judged at once: a Read in it, which
/// asked before, runs without asking after (spec review of c281ae5).
#[test]
#[cfg(windows)]
fn an_added_folder_changes_how_a_call_in_it_is_judged() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let read = |id| read_call(id, r"D:\p\extraA\a.txt");
    let turns = vec![
        vec![read("toolu_p27_000008")],
        text("One."),
        vec![read("toolu_p27_000009")],
        text("Two."),
    ];
    let (mut shell, record, _) = panel_shell(&mut boot, turns, none, extra_files(), None);
    shell.enter("Read it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 2);

    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    shell.enter("Read it again.");
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4, "no prompt stopped the second Read");
    let result = ToolResult::ran("toolu_p27_000009", "1\talpha\n2\t", None);
    assert_eq!(
        requests[3].messages.last(),
        Some(&Message::UserBlocks(vec![Content::ToolResult(result)]))
    );
}

/// fixtures/context/tool-search-select-print.json puts a separate paragraph after
/// the directory listing in the environment. These tests run another vendor's Model, which is
/// offered the four Task tools by default (ADR 0059), with Actions that are not marked as the
/// interactive shell's, which lists Monitor, EnterWorktree and ExitWorktree.
#[cfg(windows)]
fn announced_environment(environment: &Environment) -> String {
    format!("{}\n\nThe following deferred tools are now available via ToolSearch. Their schemas are NOT loaded — calling them directly will fail with InputValidationError. Use ToolSearch with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:\nCronCreate\nCronDelete\nCronList\nEnterWorktree\nExitWorktree\nMonitor\nNotebookEdit\nSendMessage\nTaskCreate\nTaskGet\nTaskList\nTaskStop\nTaskUpdate\nWebFetch\nWebSearch", environment_text(environment))
}

/// A folder the Workspace tab removes before the Session's first request is no longer listed in
/// that request's environment message. What the comparator sends then is not measured.
#[test]
#[cfg(windows)]
fn a_folder_removed_before_the_first_request_leaves_the_environment() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let environment = Environment {
        working: PathBuf::from(r"D:\p\ws"),
        repository: false,
        additional: Vec::new(),
        platform: "win32".into(),
    };
    let context = Context {
        environment: Some(environment_text(&environment)),
        ..Context::default()
    };
    let turns = vec![text("One.")];
    let (mut shell, record, _) = panel_shell(&mut boot, turns, none, extra_files(), Some(context));
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    shell.enter("/permissions");
    for _ in 0..3 {
        shell.key(Key::Right);
    }
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    shell.prompt("Hi");
    let requests = record.provider.requests();
    assert_eq!(
        requests[0].context.environment.as_deref(),
        Some(announced_environment(&environment).as_str())
    );
    assert_eq!(requests[0].messages, [user("Hi")]);
}

/// A folder the Workspace tab removes after the Session's first request, before the environment
/// update that announces it is sent, is withdrawn from the next request. What the comparator
/// sends then is not measured.
#[test]
#[cfg(windows)]
fn a_folder_removed_before_its_update_is_sent_is_withdrawn() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let turns = vec![text("One."), text("Two.")];
    let (mut shell, record, _) = panel_shell(&mut boot, turns, none, extra_files(), None);
    shell.prompt("Hi");
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    shell.enter("/permissions");
    for _ in 0..3 {
        shell.key(Key::Right);
    }
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    shell.prompt("Again");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].messages,
        [user("Hi"), assistant("One."), user("Again")]
    );
}

/// dialog-no and the declined trust question: choice 3, Esc at the dialog and No at the trust
/// question each leave 'Did not add …' and add nothing.
#[test]
#[cfg(windows)]
fn add_dir_declined_or_cancelled_adds_nothing() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    let declined = result(
        r"/add-dir D:\p\extraA",
        r"Did not add D:\p\extraA as a working directory.",
    );
    // No, leave it out.
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Enter);
    // 3. No.
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert_panel(&shell, &add_dir_dialog(r"D:\p\extraA", 2));
    shell.key(Key::Enter);
    // Esc at the dialog.
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [declined.clone(), declined.clone(), declined]
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    assert!(log.lock().unwrap().is_empty());
}

/// noArgumentForm, noArgumentEsc and noarg-typed: bare /add-dir opens the path form; Esc leaves
/// 'Did not add a working directory.'; a typed path goes to the trust question and Yes adds it for
/// the Session without the three choices.
#[test]
#[cfg(windows)]
fn bare_add_dir_takes_a_path_or_esc() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter("/add-dir");
    let mut form = strings(&[
        "",
        "  Add directory to workspace",
        "",
        "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on.",
        "",
        "  Directory path",
        "  > ../other-project",
        "",
        "  Enter to add · Esc to cancel",
    ]);
    form[0] = overline();
    assert_panel(&shell, &form);
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [result("/add-dir", "Did not add a working directory.")]
    );
    shell.enter("/add-dir");
    typed(&mut shell, r"D:\p\extraA");
    assert_extra_a_completion(&shell);
    shell.key(Key::Enter);
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 0));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(
        shell.transcript[1],
        result(
            "/add-dir",
            r"Added D:\p\extraA as a working directory for this session · /permissions to manage"
        )
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
}

/// Evidence 1584c57c-c06a-4cd3-a62a-4ed1bdb9b278: before the Session's first request the
/// environment message lists the added folder; after one, the next request carries the
/// environment update after its prompt (ADR 0048), and the one after it keeps it there.
#[test]
#[cfg(windows)]
fn an_added_folder_is_announced_to_the_next_request() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let environment = Environment {
        working: PathBuf::from(r"D:\p\ws"),
        repository: false,
        additional: Vec::new(),
        platform: "win32".into(),
    };
    let context = Context {
        environment: Some(environment_text(&environment)),
        ..Context::default()
    };
    let turns = vec![text("One."), text("Two."), text("Three.")];
    let (mut shell, record, _) = panel_shell(&mut boot, turns, none, extra_files(), Some(context));
    let add = |shell: &mut Shell, folder: &str| {
        shell.enter(&format!("/add-dir {folder}"));
        shell.key(Key::Down);
        shell.key(Key::Enter);
        shell.key(Key::Enter);
    };
    add(&mut shell, r"D:\p\extraA");
    shell.prompt("Hi");
    add(&mut shell, r"D:\p\extraB");
    shell.prompt("Again");
    shell.prompt("Once more");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 3);
    let listed = Environment {
        additional: vec![PathBuf::from(r"D:\p\extraA")],
        ..environment
    };
    assert_eq!(
        requests[0].context.environment.as_deref(),
        Some(announced_environment(&listed).as_str())
    );
    assert_eq!(requests[0].messages, [user("Hi")]);
    let update = Message::System(
        "# Environment update\n - Additional working directories added:\n  - D:\\p\\extraB".into(),
    );
    assert_eq!(requests[1].messages[2..], [user("Again"), update.clone()]);
    assert_eq!(
        requests[2].messages[2..],
        [user("Again"), update, assistant("Two."), user("Once more")]
    );
    assert_eq!(
        requests[2].context.environment, requests[0].context.environment,
        "the first environment message stays as it was sent"
    );
}

#[test]
#[cfg(windows)]
fn slash_resume_drops_added_folders_and_unsent_updates() {
    let mut boot = Boot::default();
    let turns = vec![text("One."), text("Two.")];
    let (launch, sources) = seeded();
    let (mut shell, record, _) = panel_shell(
        &mut boot,
        turns,
        (launch.clone(), sources.clone()),
        extra_files(),
        None,
    );
    shell.prompt("Before.");
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_eq!(shell.conversation.places().unwrap().additional().len(), 1);
    shell.key(Key::BackTab);
    let sources: Vec<_> = sources.iter().map(|(s, settings)| (*s, settings)).collect();
    let policy = Policy::new(&launch, &sources, true);
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: None,
    };
    shell
        .conversation
        .resume_session(policy, places, Default::default());
    assert!(shell.conversation.places().unwrap().additional().is_empty());
    assert_eq!(shell.conversation.mode(), Mode::Default);
    shell.prompt("After.");
    let requests = record.provider.requests();
    assert_eq!(requests[1].messages, [user("After.")]);
    assert!(!requests[1]
        .context
        .environment
        .as_deref()
        .unwrap()
        .contains("extraA"));
    shell.enter("/permissions");
    let rows = shell.screen().join("\n");
    assert!(rows.contains("cli-allow") && rows.contains("user-allow"));
}

/// A folder /add-dir added for the Session stays a working directory through /clear. The new
/// Session's environment message names it, and no update follows the prompt, though the update
/// was not sent before the clear: the comparator's first request after /clear is the prompt and
/// that message (measured on the pinned 2.1.337 on 2026-12-14; ticket 34's comment of that day).
#[test]
#[cfg(windows)]
fn clear_keeps_an_added_folder_and_names_it_in_the_new_environment() {
    let scratch = Scratch::new("clear-keeps-add-dir");
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let turns = vec![text("One."), text("Two.")];
    let (mut shell, record, _) = panel_shell(&mut boot, turns, none, extra_files(), None);
    shell.prompt("Hi");
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    shell.conversation.clear(cleared_journal(&scratch));
    assert_eq!(
        shell.conversation.places().unwrap().additional(),
        [PathBuf::from(r"D:\p\extraA")]
    );
    shell.prompt("Again");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].messages, [user("Again")]);
    let environment = requests[1].context.environment.as_deref().unwrap();
    assert!(
        environment.contains(" - Additional working directories:\n  - D:\\p\\extraA\n"),
        "{environment}"
    );
}

/// settings-key-order-and-detailed-view-120x40's detailed-ctrlc-draft and detailed-ctrlc-empty:
/// Ctrl+C leaves the detailed view, keeps the draft and arms no exit, and a second one clears the
/// draft.
#[test]
fn ctrl_c_leaves_the_detailed_view_and_keeps_the_draft() {
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    typed(&mut shell, "c09 draft");
    shell.key(Key::CtrlO);
    assert_eq!(shell.screen()[39], view::DETAILED_FOOTER);
    assert!(shell.key(Key::CtrlC).is_empty(), "the session stays open");
    assert_eq!(shell.screen()[39], "  ⏸ manual mode on");
    assert_eq!(shell.composer.draft().text(), "c09 draft");
    assert!(shell.key(Key::CtrlC).is_empty(), "the session stays open");
    assert!(shell.composer.draft().is_empty());
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
}

/// detailed-ctrld and detailed-paste: Ctrl+D, once or twice, and a paste leave the detailed view
/// as it is, and Ctrl+O returns to an empty composer.
#[test]
fn ctrl_d_and_a_paste_leave_the_detailed_view_unchanged() {
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    let normal = shell.screen();
    shell.key(Key::CtrlO);
    let detailed = shell.screen();
    assert!(shell.key(Key::CtrlD).is_empty());
    assert!(shell.key(Key::CtrlD).is_empty());
    let paste = Input::Paste("c09 pasted text".into());
    assert!(shell.input(paste, Instant::now(), WIDTH, HEIGHT).is_empty());
    assert_eq!(shell.screen(), detailed);
    shell.key(Key::CtrlO);
    assert_eq!(shell.screen(), normal);
}

/// With only a draft there is nothing to collapse. Both Ctrl+E presses leave the detailed
/// transcript unchanged. Esc and q return to the composer with the draft and no exit hint.
#[test]
fn ctrl_e_keeps_the_draft_only_view_and_escape_or_q_restores_the_composer() {
    for leave in [Key::Esc, Key::Char('q')] {
        let mut boot = Boot::default();
        let (mut shell, _) = from_project(&mut boot, None);
        typed(&mut shell, "c09 draft");
        let composer = shell.rows(36, 39);
        shell.key(Key::CtrlO);
        let detailed = shell.screen();
        assert_eq!(detailed[39], view::DETAILED_FOOTER);
        for _ in 0..2 {
            assert!(shell.key(Key::CtrlE).is_empty());
            assert_eq!(shell.screen(), detailed, "{leave:?}");
        }
        assert!(shell.key(leave).is_empty(), "{leave:?}");
        assert!(!shell.conversation.detailed(), "{leave:?}");
        assert_eq!(shell.composer.draft().text(), "c09 draft");
        assert_eq!(shell.rows(36, 39), composer, "{leave:?}");
    }
}

/// rewind-summarize-120x40.json, with a tracked edit and a malformed reply as negative checks.
#[test]
fn rewind_summary_preserves_files_and_commits_only_a_valid_reply() {
    for valid in [false, true] {
        let scratch = Scratch::new("rewind-summary-edit");
        let mut boot = Boot::default();
        let reply = if valid {
            "<summary>Edited.</summary>"
        } else {
            "Incomplete."
        };
        let (mut shell, record) =
            rewind_turns(&mut boot, &scratch, 2, vec![text(reply), text("Next.")]);
        let journal = || std::fs::read(rewind_path(&scratch.0)).unwrap();
        let file = || std::fs::read(scratch.0.join("notes.txt")).unwrap();
        let (before, edited) = (journal(), file());
        shell.enter("/rewind");
        for key in [Key::Up, Key::Enter, Key::Down, Key::Down, Key::Down] {
            shell.conversation.drawn();
            shell.key(key);
        }
        shell.conversation.drawn();
        shell.enter("Keep 4");
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(file(), edited);
        assert_eq!(record.provider.requests().len(), 4);
        if valid {
            assert_eq!(shell.composer.draft().text(), "Edit the notes.");
            assert_ne!(journal(), before);
        } else {
            assert_eq!(journal(), before);
            assert!(shell
                .screen()
                .iter()
                .any(|r| r.contains("No usable summary returned")));
            shell.key(Key::Esc);
            shell.prompt("Continue.");
            let requests = record.provider.requests();
            let n = requests[3].messages.len() - 1;
            assert_eq!(requests[3].messages[..n], requests[4].messages[..n]);
        }
    }
}

#[test]
fn dialog_cancellation_distinguishes_rewind_selection_and_summary() {
    let scratch = Scratch::new("rewind-cancel");
    let mut boot = Boot::default();
    let (mut shell, _) = rewind_turns(&mut boot, &scratch, 1, vec![text(SUMMARY)]);
    shell.enter("/rewind");
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.conversation.drawn();
    let selected = shell.screen();
    let at = Instant::now();
    shell.input(Input::Key(Key::CtrlC), at, WIDTH, HEIGHT);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
    assert!(shell.conversation.modal());
    let later = at + Duration::from_secs(1);
    shell.composer.expire(later);
    shell.tick(later);
    assert_eq!(shell.screen(), selected);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.conversation.drawn();
    assert!(shell.conversation.busy());
    shell.key(Key::CtrlC);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to cancel");
    assert!(shell.conversation.busy());
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(!shell.conversation.modal());
    assert!(!shell.conversation.busy());
}

/// Escape while the helper owns the panel discards even an already queued reply.
#[test]
fn rewind_summary_escape_discards_a_late_reply() {
    let scratch = Scratch::new("rewind-summary-escape");
    let mut boot = Boot::default();
    let (mut shell, record) = rewind_turns(
        &mut boot,
        &scratch,
        2,
        vec![
            text("<summary>Should be discarded.</summary>"),
            text("Continued."),
        ],
    );
    let journal = || std::fs::read(rewind_path(&scratch.0)).unwrap();
    let before = journal();
    let screen = shell.screen();
    shell.enter("/rewind");
    for key in [
        Key::Up,
        Key::Enter,
        Key::Down,
        Key::Down,
        Key::Down,
        Key::Enter,
    ] {
        shell.conversation.drawn();
        shell.key(key);
    }
    assert!(shell.conversation.busy());
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Compacting conversation")));
    shell.conversation.drawn();
    shell.conversation.queue_completed_operation();
    shell.input_step(Instant::now(), |shell| shell.key(Key::Esc));
    shell.tick(Instant::now());
    assert!(!shell.conversation.busy());
    assert_eq!(shell.screen(), screen);
    assert_eq!(journal(), before);
    shell.prompt("Continue.");
    let requests = record.provider.requests();
    let n = requests[3].messages.len() - 1;
    assert_eq!(requests[3].messages[..n], requests[4].messages[..n]);
}

fn summary_at(shell: &mut Shell, up: usize, before: bool) {
    shell.enter("/rewind");
    for _ in 0..up {
        shell.key(Key::Up);
    }
    shell.key(Key::Enter);
    // Both menus end in From, Up to, Never mind.
    for _ in 0..if before { 2 } else { 3 } {
        shell.key(Key::Up);
    }
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
}

const SUMMARY: &str = "<summary>Condensed.</summary>";

/// MEASURED-failed-turns.md, t-live and t-resume: keep the exchange, without the error.
#[test]
fn rewind_summary_failed_follow_up() {
    for before in [false, true] {
        let scratch = Scratch::new("summary-failed");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        let (mut shell, provider) = failed_follow_up_shell(&mut boot, &path, &scratch.0);
        for line in ["A", "B", "C"] {
            shell.prompt(line);
        }
        let requests = provider.requests();
        let exchange = &requests[1].messages;
        assert!(matches!(exchange.as_slice(),
            [Message::User(a), Message::AssistantBlocks(call), Message::UserBlocks(result)]
            if a == "A" && *call == select_tool("one", "WebFetch")
                && matches!(&result[..], [Content::ToolResult(r)] if r.tool_use_id == "one")));
        assert_eq!(requests[2].messages[..3], *exchange);
        assert_eq!(requests[2].messages[3..], [user("B")]);
        shell.enter("/rewind");
        shell.key(Key::Home);
        assert!(shell.screen().iter().any(|r| r == "  ❯ A"));
        shell.key(Key::Esc);
        summary_at(&mut shell, 1, before);
        assert!(!shell.conversation.rewind_open());
        shell.key(Key::CtrlU);
        shell.prompt("D");
        let requests = provider.requests();
        assert_eq!(requests[4].messages[..3], *exchange);
        let live = &requests.last().unwrap().messages;
        if before {
            assert!(matches!(live.as_slice(),
                [Message::UserBlocks(_), Message::UserBlocks(c), Message::System(_),
                 Message::AssistantBlocks(_), Message::User(d)]
                if *c == text("C") && d == "D"));
        } else {
            assert_eq!(live[..3], *exchange);
        }
        drop(shell);
        let (_writer, records) = Writer::open(path, &scratch.0, Entrypoint::Shell).unwrap();
        assert!(
            matches!(&records[2],Record::Message(Message::UserBlocks(b)) if matches!(b[0], Content::ToolResult(_)))
        );
        let end = records
            .iter()
            .position(|r| matches!(r, Record::RewindSummary(_)))
            .unwrap();
        let reopened = journal::reopen(records[..=end].to_vec());
        assert_eq!(reopened.history, live[..live.len() - 1], "before={before}");
    }
}

#[test]
fn rewind_summary_attachment_starts_the_turn() {
    use crate::domain::context::{Attachment, Mentioned, Reading};
    for before in [true, false] {
        let scratch = Scratch::new("summary-attachment");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        let (mut shell, _) =
            journal_shell(&mut boot, vec![text("Read.")], allow_bash(), None, &path);
        shell.conversation = shell.conversation.with_attach(Box::new(|_, _| Mentioned {
            attached: vec![Attachment {
                path: "notes.txt".into(),
                reading: Reading::Whole,
                numbered: "private".into(),
            }],
            ..Default::default()
        }));
        shell.prompt("@notes.txt");
        drop(shell);
        let (mut shell, record) = journal_shell(
            &mut boot,
            vec![text("Again."), text(SUMMARY), text("Done.")],
            allow_bash(),
            None,
            &path,
        );
        // The recording account has no durable binding. Release the transfer
        // gate with a normal prompt before trying the helper.
        shell.prompt("Again");
        summary_at(&mut shell, 2, before);
        if before {
            assert_eq!(record.provider.requests().len(), 1);
            assert!(shell
                .screen()
                .iter()
                .any(|r| r.contains("Nothing to summarize before")));
        } else {
            shell.key(Key::CtrlU);
            shell.prompt("D");
            let requests = record.provider.requests();
            assert!(matches!(requests[1].messages[0], Message::Attached(_)));
            assert!(!requests[2]
                .messages
                .iter()
                .any(|m| matches!(m, Message::Attached(_))));
        }
    }
}

#[test]
fn rewind_summary_retained_prompts() {
    for restart in [false, true] {
        for before in [false, true] {
            let scratch = Scratch::new("summary-again");
            let path = rewind_path(&scratch.0);
            let mut boot = Boot::default();
            let (mut shell, _) = journal_shell(
                &mut boot,
                vec![
                    text("One"),
                    text("Two"),
                    text("Three"),
                    text(SUMMARY),
                    text(SUMMARY),
                ],
                allow_bash(),
                None,
                &path,
            );
            for line in ["Alpha", "Bravo", "Charlie"] {
                shell.prompt(line);
            }
            summary_at(&mut shell, 2, true);
            if restart {
                drop(shell);
                shell = journal_shell(
                    &mut boot,
                    vec![text("Again."), text(SUMMARY)],
                    allow_bash(),
                    None,
                    &path,
                )
                .0;
                shell.prompt("Again");
            }
            summary_at(&mut shell, 1 + usize::from(restart), before);
            assert!(!shell.conversation.rewind_open(), "{:?}", shell.screen());
            shell.key(Key::CtrlU);
            shell.enter("/rewind");
            // Home selects Alpha. The first retained prompt is Bravo for
            // “from Charlie” and Charlie for “up to Charlie”.
            shell.key(Key::Home);
            shell.key(Key::Down);
            if before {
                shell.key(Key::Down);
            }
            let first = if before {
                "  ❯ Charlie"
            } else {
                "  ❯ Bravo"
            };
            assert!(shell.screen().iter().any(|r| r == first));
        }
    }
}

#[test]
fn rewind_summary_restore_retained_prompt() {
    for restart in [false, true] {
        let scratch = Scratch::new("summary-restore");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        let (mut shell, _) = journal_shell(
            &mut boot,
            vec![text("One"), text("Two"), text("Three"), text(SUMMARY)],
            allow_bash(),
            None,
            &path,
        );
        for line in ["Alpha", "Bravo", "Charlie"] {
            shell.prompt(line);
        }
        summary_at(&mut shell, 2, true);
        if restart {
            drop(shell);
            shell = journal_shell(&mut boot, vec![], allow_bash(), None, &path).0;
        }
        shell.enter("/rewind");
        for key in [Key::Up, Key::Up, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.composer.draft().text(), "Bravo");
        shell.key(Key::CtrlU);
        shell.prompt("Delta");
        let rows = |shell: &Shell| {
            shell
                .screen()
                .into_iter()
                .filter(|r| r.contains("Summarized") || r.contains("Alpha") || r.contains("Bravo"))
                .collect::<Vec<_>>()
        };
        let live = rows(&shell);
        drop(shell);
        let (shell, _) = journal_shell(&mut boot, vec![], allow_bash(), None, &path);
        assert_eq!(live, rows(&shell));
    }
}

#[test]
fn rewind_summary_restore_covered_prompt() {
    // Both "up to Charlie" and "from Bravo" cover Bravo.
    for (before, restart) in [(true, false), (true, true), (false, false), (false, true)] {
        let scratch = Scratch::new("summary-covered");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        let (mut shell, mut record) = journal_shell(
            &mut boot,
            vec![
                text("One"),
                text("Two"),
                text("Three"),
                text(SUMMARY),
                text("Four"),
            ],
            allow_bash(),
            None,
            &path,
        );
        for line in ["Alpha", "Bravo", "Charlie"] {
            shell.prompt(line);
        }
        summary_at(&mut shell, if before { 1 } else { 2 }, before);
        assert!(!shell.conversation.rewind_open());
        shell.key(Key::CtrlU);
        if restart {
            drop(shell);
            (shell, record) =
                journal_shell(&mut boot, vec![text("Four")], allow_bash(), None, &path);
        }
        shell.enter("/rewind");
        for key in [Key::Up, Key::Up, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.composer.draft().text(), "Bravo");
        shell.key(Key::CtrlU);
        shell.prompt("Delta");
        let original = [
            user("Alpha"),
            Message::AssistantBlocks(text("One")),
            user("Delta"),
        ];
        assert_eq!(
            record.provider.requests().last().unwrap().messages,
            original
        );
        drop(shell);
        let (mut shell, record) =
            journal_shell(&mut boot, vec![text("Five")], allow_bash(), None, &path);
        shell.prompt("Echo");
        assert_eq!(
            record.provider.requests()[0].messages[..original.len()],
            original
        );
    }
}

#[test]
fn rewind_summary_read_is_no_longer_current() {
    let scratch = Scratch::new("summary-read");
    let path = scratch.0.join("notes.txt");
    let file = path.to_str().unwrap();
    let mut boot = Boot::default();
    let (mut shell, record) = rewind_turns(
        &mut boot,
        &scratch,
        0,
        vec![
            vec![read_call("read", file)],
            text("Read."),
            text(SUMMARY),
            vec![edit_call("edit", file, "line two", "edited", None)],
            text("Edited."),
        ],
    );
    shell.prompt("Read notes");
    summary_at(&mut shell, 1, false);
    shell.key(Key::CtrlU);
    shell.prompt("Edit notes");
    let requests = record.provider.requests();
    let Some(Message::UserBlocks(blocks)) = requests[4].messages.last() else {
        panic!()
    };
    let Content::ToolResult(result) = &blocks[0] else {
        panic!()
    };
    assert!(
        result.content.contains("updated successfully"),
        "{}",
        result.content
    );
    assert!(!result.content.contains("current in your context"));
}

#[test]
fn rewind_summary_counts_only_measured_shape() {
    let scratch = Scratch::new("summary-count");
    let mut boot = Boot::default();
    let (mut shell, _) = rewind_turns(&mut boot, &scratch, 2, vec![text(SUMMARY)]);
    summary_at(&mut shell, 1, false);
    let raw = std::fs::read_to_string(rewind_path(&scratch.0)).unwrap();
    let row: serde_json::Value = serde_json::from_str(raw.lines().last().unwrap()).unwrap();
    assert!(row["rewind"].is_object());
    assert!(row["rewind"]["count"].is_null());
}

#[test]
fn rewind_summary_keeps_tool_pairs() {
    for before in [false, true] {
        let scratch = Scratch::new("summary-pairs");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        let (mut shell, record) = journal_shell(
            &mut boot,
            vec![
                select_tool("one", "WebFetch"),
                text("One"),
                select_tool("two", "NotebookEdit"),
                text("Two"),
                text(SUMMARY),
                text("Done"),
            ],
            allow_bash(),
            None,
            &path,
        );
        shell.prompt("A");
        shell.prompt("B");
        summary_at(&mut shell, 1, before);
        shell.key(Key::CtrlU);
        shell.prompt("D");
        let requests = record.provider.requests();
        let live = &requests[5].messages;
        drop(shell);
        let (mut shell, record) =
            journal_shell(&mut boot, vec![text("OK")], allow_bash(), None, &path);
        shell.prompt("E");
        let resumed = record.provider.requests();
        let replay = &resumed[0].messages;
        assert_eq!(live, &replay[..live.len()]);
        for messages in [live, replay] {
            let mut calls = Vec::new();
            let mut results = Vec::new();
            for message in messages {
                match message {
                    Message::AssistantBlocks(blocks) | Message::UserBlocks(blocks) => {
                        for block in blocks {
                            match block {
                                Content::ToolUse(call) => calls.push(call.id.as_str()),
                                Content::ToolResult(result) => {
                                    results.push(result.tool_use_id.as_str())
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            let kept = if before { "two" } else { "one" };
            assert_eq!(calls, [kept]);
            assert_eq!(results, [kept]);
        }
    }
}

#[test]
fn rewind_summary_after_full_compaction() {
    use Renderer::{Classic, Fullscreen};
    for (restart, renderer) in [
        (false, Fullscreen),
        (true, Fullscreen),
        (false, Classic),
        (true, Classic),
    ] {
        let scratch = Scratch::new("summary-compact");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        let (mut shell, _) = journal_shell(
            &mut boot,
            vec![text("One"), text(SUMMARY), text("Two"), text(SUMMARY)],
            allow_bash(),
            None,
            &path,
        );
        shell.composer.set_renderer(renderer);
        shell.prompt("Before");
        shell.prompt("/compact");
        if restart {
            drop(shell);
            let turns = vec![text("Two"), text(SUMMARY)];
            shell = tool_shell(&mut boot, turns, allow_bash(), None).0;
            open_in(&mut shell, &path, renderer);
        }
        shell.prompt("After");
        shell.enter("/rewind");
        // Before and /compact both precede the retained prompt After. The classic renderer's
        // compaction removed Before (compact-classic-120x40.json), and a reopened Session offers
        // it in no renderer, though fullscreen still draws it (compact-resume-120x40.json).
        assert_eq!(
            shell.screen().iter().any(|r| r.contains("Before")),
            renderer == Fullscreen,
            "{restart} {renderer:?}"
        );
        shell.key(Key::Home);
        for _ in 0..2 - usize::from(restart || renderer == Classic) {
            shell.key(Key::Down);
        }
        assert!(shell.screen().iter().any(|r| r == "  ❯ After"));
        shell.key(Key::Esc);
        shell.enter("/rewind");
        shell.key(Key::Up);
        assert!(shell.screen().iter().any(|r| r == "  ❯ After"));
        shell.key(Key::Enter);
        for _ in 0..2 {
            shell.key(Key::Up);
        }
        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.busy());
        assert!(!shell.conversation.rewind_open());
    }
}

#[test]
fn rewind_summary_local_checkpoint() {
    let scratch = Scratch::new("summary-local");
    let mut boot = Boot::default();
    let (mut shell, record) = rewind_turns(
        &mut boot,
        &scratch,
        0,
        vec![text("One"), text(SUMMARY), text("Two")],
    );
    assert!(shell.clear("/clear".into()));
    summary_at(&mut shell, 1, false);
    assert!(shell
        .screen()
        .iter()
        .any(|r| r.contains("Nothing to summarize after")));
    assert!(record.provider.requests().is_empty());
    shell.key(Key::Esc);
    shell.prompt("First");
    summary_at(&mut shell, 2, true);
    assert!(shell
        .screen()
        .iter()
        .any(|r| r.contains("Nothing to summarize before")));
    shell.key(Key::Esc);
    summary_at(&mut shell, 2, false);
    assert!(!shell.conversation.rewind_open());
    shell.key(Key::CtrlU);
    shell.prompt("Second");
    assert!(matches!(
        record.provider.requests()[2].messages.as_slice(),
        [Message::UserBlocks(_), Message::User(_)]
    ));
}

#[test]
fn rewind_summary_two_restores_before_sending() {
    let scratch = Scratch::new("summary-two-restores");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![
            text("One"),
            text("Two"),
            text("Three"),
            text(SUMMARY),
            text("Four"),
        ],
        allow_bash(),
        None,
        &path,
    );
    for line in ["Alpha", "Bravo", "Charlie"] {
        shell.prompt(line);
    }
    summary_at(&mut shell, 2, true);
    for draft in ["Charlie", "Bravo"] {
        shell.enter("/rewind");
        for key in [Key::Up, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.composer.draft().text(), draft);
        shell.key(Key::CtrlU);
    }
    shell.prompt("Delta");
    let requests = record.provider.requests();
    let live = &requests[4].messages;
    assert!(matches!(
        live.as_slice(),
        [Message::UserBlocks(_), Message::User(_)]
    ));
    drop(shell);
    let (mut shell, record) = journal_shell(&mut boot, vec![text("OK")], allow_bash(), None, &path);
    shell.prompt("Echo");
    assert_eq!(*live, record.provider.requests()[0].messages[..live.len()]);
}

fn transfer_shell<'a>(
    boot: &'a mut Boot,
    source: &Arc<Recording>,
    target: &Arc<Recording>,
) -> Shell<'a> {
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: Default::default(),
        ended: Default::default(),
    });
    let actions = Actions::new(Policy::default(), read_places(), effects);
    let conversation = talk(chat(&[source.clone(), target.clone()]))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell
}

fn failing_source(turns: Vec<Vec<Content>>) -> Arc<Recording> {
    let (provider, release) = anthropic()
        .turns(turns)
        .scripted(vec![], Some(answered(400, "failed")));
    drop(release);
    provider.shared()
}

fn fail_first(shell: &mut Shell, source: &Recording) {
    shell.prompt("A");
    assert_eq!(source.requests()[0].messages, [user("A")]);
    assert!(
        matches!(shell.transcript.last(), Some(Entry::Notice(s)) if s.contains("API Error: 400"))
    );
}

// /model asks at selection. If the question is missing, still submit so the
// mock measures what crossed the Provider boundary without an answer.
fn switch_and_submit(shell: &mut Shell, target: &Recording, accept: bool, line: &str) {
    shell.enter("/model openai::openai-default");
    let asked = shell.screen().iter().any(|r| r == "  Switch model?");
    assert_eq!(target.requests().len(), 0);
    if asked {
        if !accept {
            shell.key(Key::Down);
        }
        shell.key(Key::Enter);
        assert_eq!(target.requests().len(), 0);
    }
    shell.prompt(line);
    if !asked {
        assert_eq!(target.requests().len(), 0, "sent without consent");
    }
    assert!(asked);
}

#[test]
fn failed_turn_same_destination() {
    let mut boot = Boot::default();
    let source = failing_source(vec![]);
    let target = openai().shared();
    let mut shell = transfer_shell(&mut boot, &source, &target);
    fail_first(&mut shell, &source);
    shell.prompt("B");
    assert_eq!(source.requests()[1].messages, [user("A"), user("B")]);
    assert!(target.requests().is_empty());
}

#[test]
fn failed_turn_switch_yes() {
    let mut boot = Boot::default();
    let source = failing_source(vec![]);
    let target = openai().shared();
    let mut shell = transfer_shell(&mut boot, &source, &target);
    fail_first(&mut shell, &source);
    switch_and_submit(&mut shell, &target, true, "B");
    assert_eq!(source.requests().len(), 1);
    assert_eq!(target.requests().len(), 1);
    assert_eq!(target.requests()[0].messages, [user("A"), user("B")]);
}

#[test]
fn failed_turn_switch_no() {
    for rewind in [false, true] {
        let mut boot = Boot::default();
        let source = failing_source(vec![]);
        let target = openai().shared();
        let mut shell = transfer_shell(&mut boot, &source, &target);
        fail_first(&mut shell, &source);
        if rewind {
            shell.prompt("later");
            shell.enter("/rewind");
            for key in [Key::Up, Key::Enter, Key::Enter] {
                shell.key(key);
            }
            assert_eq!(shell.composer.draft().text(), "later");
            shell.key(Key::CtrlU);
        }
        switch_and_submit(&mut shell, &target, false, "B");
        assert!(target.requests().is_empty());
        assert_eq!(
            source.requests().last().unwrap().messages,
            [user("A"), user("B")]
        );
    }
}

#[test]
fn failed_turn_switch_compact() {
    let mut boot = Boot::default();
    let source = failing_source(vec![]);
    let target = openai().shared();
    let mut shell = transfer_shell(&mut boot, &source, &target);
    fail_first(&mut shell, &source);
    switch_and_submit(&mut shell, &target, true, "/compact");
    assert!(target.requests().is_empty());
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/compact",
            "Submit a prompt before compacting this Session."
        ))
    );
    shell.prompt("B");
    assert_eq!(target.requests()[0].messages, [user("A"), user("B")]);
}

#[test]
fn failed_turn_switch_after_tool() {
    for accept in [true, false] {
        let mut boot = Boot::default();
        let source = failing_source(vec![select_tool("one", "WebFetch")]);
        let target = openai().shared();
        let mut shell = transfer_shell(&mut boot, &source, &target);
        fail_first(&mut shell, &source);
        let mut expected = source.requests()[1].messages.clone();
        assert!(matches!(&expected[2], Message::UserBlocks(b)
            if matches!(&b[..], [Content::ToolResult(r)] if r.tool_use_id == "one")));
        expected.push(user("B"));
        if accept {
            switch_and_submit(&mut shell, &target, true, "/compact");
            assert!(target.requests().is_empty());
            shell.prompt("B");
            assert_eq!(target.requests()[0].messages, expected);
        } else {
            switch_and_submit(&mut shell, &target, false, "B");
            assert!(target.requests().is_empty());
            assert_eq!(source.requests()[2].messages, expected);
        }
    }
}

#[test]
fn failed_turn_unsent_switch() {
    let mut boot = Boot::default();
    let source = anthropic().shared();
    let target = openai().shared();
    let mut shell = shell(&mut boot, talk(chat(&[source.clone(), target.clone()])).0);
    shell.prompt("A");
    assert!(source.requests().is_empty());
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.enter("/model openai::openai-default");
    assert!(!shell.screen().iter().any(|r| r == "  Switch model?"));
    assert!(target.requests().is_empty());
    shell.prompt("B");
    assert_eq!(target.requests()[0].messages, [user("B")]);
}

#[test]
fn previous_session_failed_turn_transfer() {
    for changed in [true, false] {
        // Saved-account fingerprints are only available on Windows.
        if !changed && !cfg!(windows) {
            continue;
        }
        let scratch = Scratch::new("previous-failed-transfer");
        let mut boot = Boot::default();
        let source = failing_source(vec![]);
        let target = openai().shared();
        let store = Memory::default()
            .with("anthropic", saved_account("home", ANTHROPIC_KEY))
            .with("openai", saved_account("other", OPENAI_KEY));
        let mut chat = chat_over(&[source.clone(), target.clone()], Box::new(store));
        chat.login("anthropic").unwrap();
        let mut shell = shell(&mut boot, talk(chat).0);
        shell.workspace = scratch.0.clone();
        let data = scratch.0.join("data");
        shell.session_data = Some(data.clone());
        assert!(shell.clear("/clear".into()));
        let previous = shell.session.clone();
        fail_first(&mut shell, &source);
        assert!(shell.clear("/clear".into()));
        let path = crate::adapters::output::journal::path(&data, &scratch.0, &previous);
        let lines = journal_lines(&path);
        let [.., prompt, error] = lines.as_slice() else {
            panic!("missing failed Turn");
        };
        assert_eq!(prompt["type"], "user");
        assert_eq!(error["type"], "turn-error");
        assert_eq!(error["parentUuid"], prompt["uuid"]);
        let current = shell.session.clone();
        if changed {
            shell.login_recording("openai");
            shell.enter("/model openai::openai-default");
            for answer in ["\r", "\x1b"] {
                shell.enter("/rewind");
                shell.key(Key::Home);
                assert!(target.requests().is_empty());
                assert!(!resume_previous(&mut shell, answer));
                assert_eq!(shell.session, current);
                assert!(!shell.conversation.rewind_open());
                assert!(!shell.conversation.turn_running());
                assert!(target.requests().is_empty());
            }
        }
        shell.enter("/rewind");
        shell.key(Key::Home);
        assert!(resume_previous(
            &mut shell,
            if changed { "\x1b[A\r" } else { "" }
        ));
        assert_eq!(shell.session, previous);
        assert_eq!(source.requests().len(), 1);
        assert!(target.requests().is_empty());
        shell.prompt("B");
        let destination = if changed { &target } else { &source };
        let requests = destination.requests();
        assert_eq!(requests.len(), if changed { 1 } else { 2 });
        assert_eq!(requests.last().unwrap().messages, [user("A"), user("B")]);
    }
}

#[test]
fn failed_turn_switch_reopened() {
    let scratch = Scratch::new("failed-transfer");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let source = failing_source(vec![]);
    let target = openai().shared();
    let mut shell = transfer_shell(&mut boot, &source, &target);
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    fail_first(&mut shell, &source);
    drop(shell);
    let mut shell = transfer_shell(&mut boot, &source, &target);
    let (writer, kept) = Writer::open(path, &scratch.0, Entrypoint::Shell).unwrap();
    let reopened = journal::reopen(kept);
    let recorder = Recorder::reopened(Box::new(writer), &reopened);
    shell.transcript = shell.conversation.open_journal(recorder, &reopened);
    switch_and_submit(&mut shell, &target, true, "B");
    assert_eq!(target.requests().len(), 1);
    assert_eq!(target.requests()[0].messages, [user("A"), user("B")]);
}

#[test]
fn failed_turn_transport_and_status_rows() {
    for error in [
        TurnError::Cut,
        TurnError::Unreachable(Connection::Refused),
        TurnError::Failed("bad stream".into()),
        answered(401, "refused"),
        TurnError::Invalid("local".into()),
    ] {
        let sent = !matches!(error, TurnError::Invalid(_));
        let scratch = Scratch::new("failure-reasons");
        let path = rewind_path(&scratch.0);
        let (provider, release) = anthropic().scripted(vec![], Some(error));
        drop(release);
        let provider = provider.shared();
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
        shell.login_recording("anthropic");
        shell.transcript.clear();
        let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        shell.prompt("A");
        let rows = shell.transcript.clone();
        let tail = std::fs::read(&path).unwrap();
        shell.prompt("B");
        let live = &provider.requests()[1].messages;
        drop(shell);
        if sent {
            assert_eq!(live, &[user("A"), user("B")]);
            check_replay(&scratch, tail, &rows, live);
        } else {
            assert_eq!(live, &[user("B")]);
            assert!(!journal_lines(&path)
                .iter()
                .any(|r| r["type"] == "turn-error"));
        }
    }
}

#[test]
fn failed_turn_masks_both_error_fields() {
    let error = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: format!("failed {ANTHROPIC_KEY}"),
        kind: Some(ANTHROPIC_KEY.into()),
        ..Default::default()
    }));
    let mut boot = Boot::default();
    let (mut shell, gate) = scripted(&mut boot, vec![], Some(error));
    drop(gate);
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.prompt("A");
    let records = journal.records.lock().unwrap();
    assert!(
        matches!(records.last(), Some(Record::TurnError {text, status: Some(400), kind: Some(kind)})
        if text == "API Error: 400 failed <token>" && kind == "<token>")
    );
}

#[test]
fn failed_turn_keeps_prompt_and_completed_rounds() {
    for (base, rounds) in [(false, 0), (true, 0), (true, 1), (true, 2)] {
        let scratch = Scratch::new("failed-rounds");
        let path = rewind_path(&scratch.0);
        let file = r"D:\p\ws\notes.txt";
        let mut turns = vec![];
        if base {
            turns.push(text("ok"));
        }
        for id in ["one", "two"].into_iter().take(rounds) {
            turns.push(vec![read_call(id, file)]);
        }
        let (provider, release) = anthropic()
            .turns(turns)
            .scripted(vec![], Some(answered(400, "failed")));
        drop(release);
        let mut boot = Boot::default();
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            allow_bash(),
            None,
            read_places(),
            vec![(file.into(), b"notes".to_vec())],
            true,
        );
        let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        if base {
            shell.prompt("base");
        }
        shell.prompt("A");
        let rows = shell.transcript.clone();
        assert!(matches!(rows.last(), Some(Entry::Notice(s)) if s.contains("API Error: 400")));
        let tail = std::fs::read(&path).unwrap();
        shell.prompt("B");
        let requests = record.provider.requests();
        let live = &requests.last().unwrap().messages;
        let at = usize::from(base) * 2;
        assert_eq!(live[at], user("A"));
        assert_eq!(live.len(), at + rounds * 2 + 2);
        for (i, id) in ["one", "two"].into_iter().take(rounds).enumerate() {
            let start = at + 1 + 2 * i;
            assert_eq!(
                live[start],
                Message::AssistantBlocks(vec![read_call(id, file)])
            );
            assert!(matches!(&live[start + 1], Message::UserBlocks(b)
                if matches!(&b[..], [Content::ToolResult(r)] if r.tool_use_id == id)));
        }
        assert_eq!(live.last(), Some(&user("B")));
        shell.enter("/rewind");
        shell.key(Key::Up);
        shell.key(Key::Up);
        assert!(shell.screen().iter().any(|r| r == "  ❯ A"));
        drop(shell);
        check_replay(&scratch, tail, &rows, live);
    }
}

// Replay the exact bytes saved before the live submission, at the same path
// (summaries display it). The live writer must have been dropped.
fn check_replay(scratch: &Scratch, tail: Vec<u8>, rows: &[Entry], live: &[Message]) {
    let path = rewind_path(&scratch.0);
    std::fs::write(&path, tail).unwrap();
    let mut boot = Boot::default();
    let (mut shell, record) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("Done")]);
    assert!(record.provider.requests().is_empty());
    assert_eq!(shell.transcript, rows);
    let Some(Message::User(next)) = live.last() else {
        panic!()
    };
    shell.prompt(next);
    assert_eq!(record.provider.requests()[0].messages, live);
}

#[test]
fn queued_replacement_is_a_rewind_point_live_and_reopened() {
    // A completed replacement uses the older journal shape, without a Turn error.
    let scratch = Scratch::new("replacement-rewind");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![
            vec![bash_call("held", "echo held", "Print held")],
            text("Done"),
        ],
        allow_bash(),
        Some(("echo held", Arc::default())),
        &path,
    );
    shell.enter("A");
    shell.enter("B");
    shell.wait(|_| record.ran().len() == 1);
    shell.key(Key::SendNow);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(
        record.provider.requests()[1].messages[3],
        Message::UserBlocks(text("B"))
    );
    let check = |shell: &mut Shell| {
        shell.enter("/rewind");
        shell.key(Key::Up);
        assert!(shell.screen().iter().any(|row| row == "  ❯ B"));
    };
    check(&mut shell);
    drop(shell);
    let (mut resumed, _) = journal_shell(&mut boot, vec![], allow_bash(), None, &path);
    check(&mut resumed);
}

#[test]
fn failed_turn_queued_replacement_has_a_reopened_checkpoint() {
    let scratch = Scratch::new("failed-queue");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (provider, release) = anthropic()
        .turns(vec![
            vec![bash_call("held", "echo held", "Print held")],
            select_tool("one", "WebFetch"),
        ])
        .scripted(
            vec![Delta::Text(SUMMARY.into())],
            Some(answered(400, "failed")),
        );
    drop(release);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        allow_bash(),
        Some(("echo held", Arc::default())),
        read_places(),
        vec![],
        true,
    );
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter("start");
    shell.enter("queued");
    shell.wait(|_| record.ran().len() == 1);
    shell.key(Key::SendNow);
    shell.wait(|s| !s.conversation.busy());
    let rows = shell.transcript.clone();
    let tail = std::fs::read(&path).unwrap();
    shell.prompt("next");
    let requests = record.provider.requests();
    let mut expected = requests[2].messages.clone();
    assert_eq!(expected[3], Message::UserBlocks(text("queued")));
    assert_eq!(
        expected[4],
        Message::AssistantBlocks(select_tool("one", "WebFetch"))
    );
    expected.push(user("next"));
    assert_eq!(requests[3].messages, expected);
    drop(shell);
    std::fs::write(&path, tail).unwrap();
    let (mut shell, record) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("Done")]);
    shell.enter("/rewind");
    shell.key(Key::Up);
    assert!(shell.screen().iter().any(|r| r == "  ❯ queued"));
    shell.key(Key::Esc);
    assert_eq!(shell.transcript, rows);
    assert!(record.provider.requests().is_empty());
    shell.prompt("next");
    assert_eq!(record.provider.requests()[0].messages, requests[3].messages);
}

#[test]
fn failed_turn_compact_and_summary_boundaries() {
    for before in [None, Some(false), Some(true)] {
        let scratch = Scratch::new("failed-boundary");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        let (provider, release) = anthropic().scripted(
            vec![Delta::Text(SUMMARY.into())],
            Some(answered(400, "failed")),
        );
        drop(release);
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            allow_bash(),
            None,
            read_places(),
            vec![],
            true,
        );
        let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        shell.prompt("A");
        if let Some(up_to) = before {
            shell.prompt("B");
            summary_at(&mut shell, 1, up_to);
            assert!(!shell.conversation.rewind_open());
            shell.key(Key::CtrlU);
        } else {
            shell.prompt("/compact");
        }
        let rows = shell.transcript.clone();
        let tail = std::fs::read(&path).unwrap();
        shell.prompt("next");
        let requests = record.provider.requests();
        let summary = &requests[requests.len() - 2].messages;
        assert_eq!(summary[0], user("A"));
        let live = &requests.last().unwrap().messages;
        match before {
            None => assert!(matches!(&live[..], [Message::Summary(_), Message::User(_)])),
            Some(false) => assert_eq!(live[0], user("A")),
            Some(true) => assert!(
                matches!(&live[..], [Message::UserBlocks(_), Message::UserBlocks(b), ..] if *b == text("B"))
            ),
        }
        drop(shell);
        check_replay(&scratch, tail, &rows, live);
    }
}

fn failed_follow_up_shell<'a>(
    boot: &'a mut Boot,
    path: &Path,
    workspace: &Path,
) -> (Shell<'a>, Arc<Recording>) {
    let (provider, release) = anthropic()
        .turns(vec![select_tool("one", "WebFetch")])
        .scripted(
            vec![Delta::Text(SUMMARY.into())],
            Some(answered(400, "failed")),
        );
    drop(release);
    let provider = provider.shared();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: Default::default(),
        ended: Default::default(),
    });
    let actions = Actions::new(Policy::default(), read_places(), effects);
    let conversation = talk(chat(std::slice::from_ref(&provider)))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    let writer = Writer::create(path.to_path_buf(), workspace, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    (shell, provider)
}

fn withdrawn_shell<'a>(
    boot: &'a mut Boot,
    path: &Path,
    workspace: &Path,
) -> (Shell<'a>, Arc<Recording>, std::sync::mpsc::Sender<()>) {
    let (provider, release) = anthropic().scripted(
        vec![Delta::Text(SUMMARY.into())],
        Some(TurnError::Interrupted),
    );
    let provider = provider.shared();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: Default::default(),
        ended: Default::default(),
    });
    let actions = Actions::new(Policy::default(), read_places(), effects);
    let conversation = talk(chat(std::slice::from_ref(&provider)))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    let writer = Writer::create(path.to_path_buf(), workspace, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    (shell, provider, release)
}

fn reopen_shell<'a>(
    boot: &'a mut Boot,
    path: &Path,
    workspace: &Path,
    turns: Vec<Vec<Content>>,
) -> (Shell<'a>, ToolRecord) {
    let (mut shell, record) = tool_shell(boot, turns, allow_bash(), None);
    let (writer, kept) = Writer::open(path.to_path_buf(), workspace, Entrypoint::Shell).unwrap();
    let reopened = journal::reopen(kept);
    let recorder = Recorder::reopened(Box::new(writer), &reopened);
    shell.transcript = shell.conversation.open_journal(recorder, &reopened);
    (shell, record)
}

#[test]
fn rewind_restore_after_failed_follow_up_without_summary() {
    let scratch = Scratch::new("restore-failed-no-summary");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (mut shell, provider) = failed_follow_up_shell(&mut boot, &path, &scratch.0);
    shell.transcript.clear();
    for line in ["A", "B", "C"] {
        shell.prompt(line);
    }
    // MEASURED-failed.md, t-live and t-rewind retain A and its tool exchange.
    let mut expected = provider.requests()[1].messages.clone();
    expected.push(user("B"));
    assert_eq!(provider.requests()[2].messages, expected);
    let before_restore = std::fs::read(&path).unwrap();
    shell.enter("/rewind");
    shell.key(Key::Up);
    shell.key(Key::Up);
    assert!(shell.screen().iter().any(|r| r == "  ❯ B"));
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_eq!(shell.composer.draft().text(), "B");
    shell.key(Key::CtrlU);
    let rows = shell.transcript.clone();
    shell.prompt("D");
    let live = provider.requests().last().unwrap().messages.clone();
    *expected.last_mut().unwrap() = user("D");
    assert_eq!(live, expected);
    drop(shell);
    std::fs::write(&path, before_restore).unwrap();
    let (mut shell, record) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("E reply")]);
    shell.enter("/rewind");
    for key in [Key::Up, Key::Up, Key::Enter, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(shell.composer.draft().text(), "B");
    shell.key(Key::CtrlU);
    assert_eq!(shell.transcript, rows);
    shell.prompt("D");
    assert_eq!(record.provider.requests()[0].messages, live);
    let lines = journal_lines(&path);
    let error = lines.iter().find(|r| r["type"] == "turn-error").unwrap();
    let last = lines.iter().rev().find(|r| r["type"] == "user").unwrap();
    assert_eq!(last["parentUuid"], error["uuid"]);
}

fn journal_lines(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// MEASURED-withdrawn.md, w-live, w-resume and w-first.
#[test]
fn withdrawn_prompt_branches_only_after_another_write() {
    for base in [false, true] {
        let scratch = Scratch::new("withdrawn-parent");
        let path = rewind_path(&scratch.0);
        let mut boot = Boot::default();
        if base {
            let (shell, _) = rewind_shell(&mut boot, &scratch, 1);
            assert!(!shell.transcript.is_empty());
        }
        let (provider, release) = anthropic().gated(&["Done"]);
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            allow_bash(),
            None,
            read_places(),
            vec![],
            true,
        );
        let (writer, reopened) = if base {
            let (writer, records) =
                Writer::open(path.clone(), &scratch.0, Entrypoint::Shell).unwrap();
            (writer, journal::reopen(records))
        } else {
            (
                Writer::create(path.clone(), &scratch.0, Entrypoint::Shell),
                Reopened::default(),
            )
        };
        let recorder = Recorder::reopened(Box::new(writer), &reopened);
        shell.transcript = shell.conversation.open_journal(recorder, &reopened);
        let original = shell.transcript.clone();
        shell.enter("A");
        shell.wait(|_| record.provider.requests().len() == 1);
        let exit = std::fs::read(&path).unwrap();
        shell.key(Key::Esc);
        drop(release);
        assert_eq!(shell.composer.draft().text(), "A");
        assert_eq!(shell.transcript, original);
        assert_eq!(std::fs::read(&path).unwrap(), exit);
        shell.key(Key::CtrlU);
        shell.prompt("B");
        let live = &record.provider.requests()[1].messages;
        let mut expected = reopened.history.clone();
        expected.push(user("B"));
        assert_eq!(*live, expected);
        let rows = shell.transcript.clone();
        shell.enter("/rewind");
        assert!(!shell.screen().iter().any(|r| r.trim_end().ends_with(" A")));
        drop(shell);
        let lines = journal_lines(&path);
        let prompts: Vec<_> = lines.iter().filter(|r| r["type"] == "user").rev().collect();
        assert_eq!(prompts[0]["parentUuid"], prompts[1]["parentUuid"]);
        let (mut shell, replay) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("Done")]);
        assert_eq!(shell.transcript, rows);
        assert!(replay.provider.requests().is_empty());
        shell.enter("/rewind");
        shell.key(Key::Up);
        assert!(shell.screen().iter().any(|r| r == "  ❯ B"));
        shell.key(Key::Enter);
        shell.key(Key::Enter);
        assert_eq!(shell.transcript, original);
        assert_eq!(shell.composer.draft().text(), "B");
        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(replay.provider.requests()[0].messages, *live);
        drop(shell);

        // Quitting at Escape instead leaves A as the last physical record.
        std::fs::write(&path, exit).unwrap();
        let (mut shell, replay) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("Done")]);
        assert!(replay.provider.requests().is_empty());
        assert!(shell.composer.draft().is_empty());
        assert_eq!(shell.transcript[..original.len()], original[..]);
        assert!(
            matches!(shell.transcript.last(), Some(Entry::Submitted { line, .. }) if line == "A")
        );
        shell.enter("/rewind");
        shell.key(Key::Up);
        assert!(shell.screen().iter().any(|r| r == "  ❯ A"));
        shell.key(Key::Esc);
        shell.prompt("B");
        let mut expected = reopened.history;
        expected.extend([
            user("A"),
            Message::AssistantBlocks(text(NO_RESPONSE)),
            user("B"),
        ]);
        assert_eq!(replay.provider.requests()[0].messages, expected);
    }
}

#[test]
fn rewind_restore_after_withdrawn_prompt_without_summary() {
    let scratch = Scratch::new("restore-withdrawn-no-summary");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (mut shell, provider, release) = withdrawn_shell(&mut boot, &path, &scratch.0);
    shell.enter("A");
    shell.wait(|_| provider.requests().len() == 1);
    shell.key(Key::Esc);
    assert_eq!(shell.composer.draft().text(), "A");
    drop(release);
    shell.key(Key::CtrlU);
    for line in ["B", "C"] {
        shell.prompt(line);
    }
    assert_eq!(provider.requests()[1].messages, [user("B")]);
    shell.enter("/rewind");
    shell.key(Key::Up);
    shell.key(Key::Up);
    assert!(shell.screen().iter().any(|r| r == "  ❯ B"));
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_eq!(shell.composer.draft().text(), "B");
    shell.key(Key::CtrlU);
    shell.prompt("D");
    let live = provider.requests().last().unwrap().messages.clone();
    assert_eq!(live, [user("D")]);
    drop(shell);
    let (mut shell, record) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("E reply")]);
    shell.prompt("E");
    let replay = &record.provider.requests()[0].messages;
    assert_eq!(replay[..live.len()], live);
}

/// MEASURED-failed-turns.md, t-rewind: restoring B keeps A's Read and error rows.
#[test]
fn rewind_summary_restore_after_failed_follow_up() {
    let scratch = Scratch::new("summary-restore-failed");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let file = fixture_path!("ws", "notes.txt");
    let (provider, release) = anthropic()
        .turns(vec![vec![read_call("read", file)]])
        .scripted(
            vec![Delta::Text(SUMMARY.into())],
            Some(answered(400, "failed")),
        );
    drop(release);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        allow_bash(),
        None,
        read_places(),
        vec![(file.into(), b"notes".to_vec())],
        true,
    );
    let provider = record.provider;
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.prompt("A");
    let before_b = shell.transcript.clone();
    let mut expected = provider.requests()[1].messages.clone();
    expected.push(user("D"));
    for line in ["B", "C"] {
        shell.prompt(line);
    }
    summary_at(&mut shell, 1, false);
    assert!(!shell.conversation.rewind_open());
    shell.key(Key::CtrlU);
    shell.enter("/rewind");
    shell.key(Key::Up);
    shell.key(Key::Up);
    assert!(
        shell.screen().iter().any(|r| r == "  ❯ B"),
        "{:?}",
        shell.screen()
    );
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_eq!(shell.composer.draft().text(), "B");
    shell.key(Key::CtrlU);
    assert_eq!(shell.transcript, before_b);
    let rows = shell.screen();
    assert!(rows.iter().any(|r| r == "❯ A"));
    assert!(rows.iter().any(|r| r == "  Read 1 file"));
    assert!(rows.iter().any(|r| r.contains("API Error: 400")));
    shell.enter("/rewind");
    shell.key(Key::Up);
    assert!(shell.screen().iter().any(|r| r == "  ❯ A"));
    shell.key(Key::Esc);
    shell.prompt("D");
    assert_eq!(provider.requests().last().unwrap().messages, expected);
    // A later summary from E keeps the exchange live and on reopen.
    shell.prompt("E");
    summary_at(&mut shell, 1, false);
    assert!(!shell.conversation.rewind_open());
    shell.key(Key::CtrlU);
    shell.prompt("F");
    let live = provider.requests().last().unwrap().messages.clone();
    assert_eq!(live[..expected.len()], expected);
    drop(shell);
    let (mut shell, record) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("G reply")]);
    shell.enter("/rewind");
    shell.key(Key::Home);
    assert!(shell.screen().iter().any(|r| r == "  ❯ A"));
    shell.key(Key::Esc);
    shell.prompt("G");
    let replay = &record.provider.requests()[0].messages;
    // MEASURED-failed.md, t-rewind. The error closes A without a synthetic reply.
    assert_eq!(replay[..live.len()], live);
}

#[test]
fn rewind_summary_restore_after_withdrawn_prompt() {
    let scratch = Scratch::new("summary-restore-withdrawn");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (mut shell, provider, release) = withdrawn_shell(&mut boot, &path, &scratch.0);
    shell.enter("A");
    shell.wait(|_| provider.requests().len() == 1);
    shell.key(Key::Esc);
    assert_eq!(shell.composer.draft().text(), "A");
    drop(release);
    shell.key(Key::CtrlU);
    let before_b = shell.transcript.clone();
    assert!(!before_b
        .iter()
        .any(|e| matches!(e, Entry::Submitted { line, .. } if line == "A")));
    for line in ["B", "C"] {
        shell.prompt(line);
    }
    summary_at(&mut shell, 1, false);
    assert!(!shell.conversation.rewind_open());
    shell.key(Key::CtrlU);
    shell.enter("/rewind");
    shell.key(Key::Up);
    shell.key(Key::Up);
    assert!(
        shell.screen().iter().any(|r| r == "  ❯ B"),
        "{:?}",
        shell.screen()
    );
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_eq!(shell.composer.draft().text(), "B");
    shell.key(Key::CtrlU);
    // Live screen and rewind picker after restoring B do not resurrect withdrawn A.
    assert_eq!(shell.transcript, before_b);
    shell.enter("/rewind");
    let picker = shell.screen();
    assert!(
        picker.iter().any(|r| r == "  Nothing to rewind to yet."),
        "{picker:?}"
    );
    shell.key(Key::Esc);
    shell.prompt("D");
    assert_eq!(provider.requests().last().unwrap().messages, [user("D")]);
    // A later summary after restoring B still omits withdrawn A on reopen.
    shell.prompt("E");
    summary_at(&mut shell, 1, false);
    assert!(!shell.conversation.rewind_open());
    shell.key(Key::CtrlU);
    shell.prompt("F");
    let live = provider.requests().last().unwrap().messages.clone();
    drop(shell);
    let (mut shell, record) = reopen_shell(&mut boot, &path, &scratch.0, vec![text("G reply")]);
    shell.prompt("G");
    let replay = &record.provider.requests()[0].messages;
    assert_eq!(replay[..live.len()], live);
}

#[test]
fn rewind_summary_command_after_restore() {
    let scratch = Scratch::new("summary-command-after-restore");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (mut shell, _) = journal_shell(
        &mut boot,
        vec![text("One"), text("Two"), text("Three"), text(SUMMARY)],
        allow_bash(),
        None,
        &path,
    );
    for line in ["Alpha", "Bravo", "Charlie"] {
        shell.prompt(line);
    }
    summary_at(&mut shell, 2, true);
    assert!(!shell.conversation.rewind_open());
    shell.enter("/rewind");
    shell.key(Key::Up);
    assert!(shell.screen().iter().any(|r| r == "  ❯ Charlie"));
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    assert_eq!(shell.composer.draft().text(), "Charlie");
    shell.key(Key::CtrlU);
    shell.prompt("/context");
    let live = shell.transcript.clone();
    assert!(live.iter().any(|e| matches!(e, Entry::Summarized(_))));
    drop(shell);
    let (shell, _) = journal_shell(&mut boot, vec![], allow_bash(), None, &path);
    assert_eq!(shell.transcript, live);
}

#[test]
fn rewind_summary_two_summaries_two_restores() {
    let scratch = Scratch::new("summary-two-two-restores");
    let path = rewind_path(&scratch.0);
    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![
            text("One"),
            text("Two"),
            text("Three"),
            text("Four"),
            text("<summary>First summary.</summary>"),
            text("Five"),
            text("<summary>Second summary.</summary>"),
            text("Six"),
        ],
        allow_bash(),
        None,
        &path,
    );
    for line in ["A", "B", "C", "D"] {
        shell.prompt(line);
    }
    shell.enter("/rewind");
    for _ in 0..3 {
        shell.key(Key::Up);
    }
    assert!(shell.screen().iter().any(|r| r == "  ❯ B"));
    shell.key(Key::Enter);
    for _ in 0..2 {
        shell.key(Key::Up);
    }
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert!(!shell.conversation.rewind_open());
    shell.prompt("E");
    shell.enter("/rewind");
    for _ in 0..3 {
        shell.key(Key::Up);
    }
    assert!(shell.screen().iter().any(|r| r == "  ❯ C"));
    shell.key(Key::Enter);
    for _ in 0..2 {
        shell.key(Key::Up);
    }
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert!(!shell.conversation.rewind_open());
    for expected in ["E", "D"] {
        shell.enter("/rewind");
        shell.key(Key::Up);
        assert!(
            shell
                .screen()
                .iter()
                .any(|r| *r == format!("  ❯ {expected}")),
            "{expected}: {:?}",
            shell.screen()
        );
        shell.key(Key::Enter);
        shell.key(Key::Enter);
        assert_eq!(shell.composer.draft().text(), expected);
        shell.key(Key::CtrlU);
    }
    shell.prompt("F");
    let live_transcript = shell.transcript.clone();
    let live_request = record.provider.requests().last().unwrap().messages.clone();
    drop(shell);
    let (mut shell, record) =
        journal_shell(&mut boot, vec![text("Seven")], allow_bash(), None, &path);
    assert_eq!(shell.transcript, live_transcript);
    shell.prompt("G");
    let replay = &record.provider.requests()[0].messages;
    assert_eq!(replay[..live_request.len()], live_request);
}
