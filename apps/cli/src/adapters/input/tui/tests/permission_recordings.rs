//! Permission prompts recorded at 120x40 in fixtures/authorization.

use super::*;
use crate::application::tools::{self, search, web_search};

const PING: &str = "Pinging 127.0.0.1 with 32 bytes of data:\r\nReply from 127.0.0.1: bytes=32 time<1ms TTL=128\r\n\r\nPing statistics for 127.0.0.1:\r\n    Packets: Sent = 1, Received = 1, Lost = 0 (0% loss),\r\nApproximate round trip times in milli-seconds:\r\n    Minimum = 0ms, Maximum = 0ms, Average = 0ms";

/// No network or processes. Replay the two commands and return no search hits.
struct Offline(Arc<Mutex<Vec<String>>>);

impl Effects for Offline {
    fn has_shell(&self) -> bool {
        true
    }

    fn bash(
        &mut self,
        shell: &tools::ShellCommand<'_>,
        _: &tools::Cancel,
    ) -> Result<tools::ShellRun, String> {
        self.0.lock().unwrap().push(shell.command.to_owned());
        let output = match shell.command {
            "ping -n 1 127.0.0.1" => PING,
            RUNNING => "FIRST_RUNNING\nFIRST_LATE",
            other => panic!("unexpected command {other}"),
        };
        Ok(tools::ShellRun {
            output: output.into(),
            code: Some(0),
            ..Default::default()
        })
    }

    fn web_search(
        &mut self,
        search: &web_search::Search<'_>,
        _: &crate::application::retry::Interrupt,
    ) -> Result<Vec<web_search::Hit>, String> {
        self.0.lock().unwrap().push(search.query.to_owned());
        Ok(Vec::new())
    }

    /// The shell looks for durable jobs at launch. Nothing else is read here.
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        assert!(
            path.ends_with(".ryuzi/scheduled_tasks.json"),
            "unexpected read of {}",
            path.display()
        );
        Err(io::ErrorKind::NotFound.into())
    }
    fn open_read(&mut self, _: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        unreachable!()
    }
    fn write(&mut self, _: &Path, _: &[u8]) -> io::Result<()> {
        unreachable!()
    }
    fn exists(&self, _: &Path) -> bool {
        false
    }
    fn is_dir(&self, _: &Path) -> bool {
        false
    }
    fn resolved(&self, _: &Path) -> Option<PathBuf> {
        None
    }
    fn find_files(
        &mut self,
        _: &search::FileQuery,
    ) -> Result<search::SearchResult<search::Found>, String> {
        unreachable!()
    }
    fn search(
        &mut self,
        _: &search::LineQuery,
    ) -> Result<search::SearchResult<search::FileHits>, String> {
        unreachable!()
    }
}

fn offline_shell<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    policy: Policy,
    directory: &Path,
) -> (Shell<'a>, ToolRecord) {
    let provider = anthropic().turns(turns).shared();
    let ran = Arc::default();
    let effects: Box<dyn Effects + Send> = Box::new(Offline(Arc::clone(&ran)));
    let actions = Actions::new(policy, read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let judgement = actions.judgement();
    let rules = Arc::new(Mutex::new(Vec::new()));
    let saved = rules.clone();
    let mut persist = rule_saver(directory);
    let workspace = directory.to_owned();
    let save: SaveRule = Box::new(move |rule| {
        // The unit test home is isolated, but an explicit XDG path may not be.
        if rule.tool == "WebSearch" && std::env::var_os("XDG_CONFIG_HOME").is_none() {
            persist(rule);
            let ignore = crate::adapters::output::profile::home_dir()
                .unwrap()
                .join(".config/git/ignore");
            assert_eq!(
                std::fs::read_to_string(ignore).unwrap(),
                "**/.ryuzi/settings.local.json\n"
            );
        } else {
            settings::add_local_allow_rule(&workspace, rule).unwrap();
        }
        saved.lock().unwrap().push(rule.text());
    });
    let conversation = talk(chat(std::slice::from_ref(&provider)))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), save);
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    let writer = Writer::create(
        directory.join("session.jsonl"),
        directory,
        Entrypoint::Shell,
    );
    shell.transcript = shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    let record = ToolRecord {
        provider,
        judgement,
        ran,
        rules,
        files: Default::default(),
        ended: Default::default(),
    };
    (shell, record)
}

/// edit-prompt-amend-shift-tab-120x40.json references the overwrite rows from
/// edit-write-remaining and the Yes input from bash-prompt-amend.
#[test]
#[cfg(windows)]
fn edit_prompt_amend_shift_tab() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\existing.txt";
    let read = read_call("toolu_m33_1", path);
    let turns = vec![
        vec![read.clone()],
        vec![write_call("toolu_m33_2", path, "new line\n")],
        text("Edits done."),
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.enter("Replace the old line.");
    shell.wait(|s| s.conversation.panel(WIDTH).is_some());
    for key in [None, Some(Key::Tab), Some(Key::BackTab)] {
        let mut rows = overwrite_prompt();
        let mut cursor = Vec::new();
        if matches!(key, Some(Key::Tab)) {
            rows[10] = " ❯ 1. Yes, and tell Ryuzi what to do next".into();
            rows[14] = " Esc to cancel".into();
            cursor.push((35, 11));
        }
        if let Some(key) = key {
            shell.key(key);
        }
        let screen = shell.screen();
        assert_eq!(screen[6], "❯ Replace the old line.");
        assert_eq!(screen[8], "  Read 1 file");
        assert_blinking(&screen[10], "Write(existing.txt)");
        assert_eq!(screen[25..], rows);
        assert_eq!(shell.inverse(), cursor);
        assert_eq!(shell.conversation.mode(), Mode::Default);
        assert_eq!(*record.files.lock().unwrap(), edit_files());
        assert!(record.rules().is_empty());
        // The recording also counts a separate title request.
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[1].messages[1..],
            [
                Message::AssistantBlocks(vec![read.clone()]),
                Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
                    "toolu_m33_1",
                    "1\told line\n2\t",
                    None,
                ))]),
            ]
        );
    }
}

fn check_rows(shell: &Shell, step: &serde_json::Value) {
    let screen = shell.screen();
    for (row, text) in step["rows"].as_object().unwrap() {
        let row: usize = row.parse().unwrap();
        let expected = text.as_str().unwrap();
        assert_eq!(screen[row], expected, "{} row {row}", step["label"]);
    }
    if let Some(cursor) = step.get("drawnCursor") {
        if cursor.is_null() {
            assert!(shell.inverse().is_empty());
        } else {
            let row = cursor["row"].as_u64().unwrap() as usize;
            let column = cursor["column"].as_u64().unwrap() as usize;
            assert_eq!(shell.inverse(), [(row, column)]);
        }
    }
}

#[test]
fn edit_saved_bash_rule() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/edit-saved-bash-rule-120x40.json"
    ))
    .unwrap();
    let steps = &fixture["steps"];
    for case in fixture["cases"].as_array().unwrap() {
        let scratch = Scratch::new("rule-edit");
        let path = scratch.0.join("session.jsonl");
        let id = case["provider"]["scripts"][0]["id"].as_str().unwrap();
        let command = "ping -n 1 127.0.0.1";
        let call = bash_call(id, command, "RULE_LOOPBACK");
        let turns = vec![vec![call.clone()], text("RULE_DONE"), text("RULE_EXTRA")];
        let mut boot = Boot::default();
        let (mut shell, record) = offline_shell(&mut boot, turns, Policy::default(), &scratch.0);
        shell.enter("RULE_PROMPT");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        check_rows(&shell, &steps[0]);
        assert_eq!(shell.screen()[9], "  ⎿  $ ping -n 1 127.0.0.1");
        let mut rows = mkdir_prompt(0);
        rows[2] = " RULE_LOOPBACK".into();
        rows[5] = format!(" {command}");
        rows[10] = "   2. Yes, and don’t ask again for: ping *".into();
        assert_eq!(shell.screen()[26..], rows);
        shell.key(Key::Down);
        check_rows(&shell, &steps[1]);
        for step in case["steps"].as_array().unwrap() {
            if let Some(words) = step["input"]["text"].as_str() {
                type_text(&mut shell, words);
            } else {
                for key in step["input"]["keys"].as_array().unwrap() {
                    shell.key(match key.as_str().unwrap() {
                        "End" => Key::End,
                        "Backspace" => Key::Backspace,
                        other => panic!("{other}"),
                    });
                }
            }
            check_rows(&shell, step);
            assert!(record.rules().is_empty());
            assert!(record.ran().is_empty());
        }

        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.busy());
        check_rows(&shell, &steps[2]);
        let screen = shell.screen();
        assert_eq!(screen[8], "  Ran 1 shell command");
        assert_eq!(screen[36], "─".repeat(WIDTH));
        assert_eq!(screen[38], "─".repeat(WIDTH));
        assert_eq!(screen[39], DEFAULT_FOOTER);
        assert_eq!(record.ran(), [command]);
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 2);
        let result = ToolResult::ran(id, PING, Some(false));
        assert_eq!(
            requests[1].messages[1..],
            [
                Message::AssistantBlocks(vec![call]),
                Message::UserBlocks(vec![Content::ToolResult(result)]),
            ]
        );
        let expected = &case["expect"];
        let result = journal_result(&path, id);
        let transcript = &expected["transcript"][0];
        assert_eq!(
            result["permissionDecision"],
            transcript["permissionDecision"]
        );
        let keys: Vec<_> = result["toolUseResult"]
            .as_object()
            .unwrap()
            .keys()
            .collect();
        assert_eq!(serde_json::json!(keys), transcript["toolUseResult"]);
        assert_eq!(result["toolUseResult"]["stdout"], PING);
        let judgement = record.judgement.lock().unwrap();
        let allowed = judgement.policy.rules(permission::Kind::Allow);
        if let Some(bytes) = expected["settingsLocalJsonBytesUtf8"].as_str() {
            assert_eq!(record.rules(), ["Bash(ping *X2)"]);
            let rule = Rule::parse("Bash(ping *X2)").unwrap();
            assert_eq!(allowed, [(rule, permission::Source::Local)]);
            let file = scratch.0.join(settings::LOCAL_FILE);
            assert_eq!(std::fs::read_to_string(file).unwrap(), bytes);
        } else {
            assert!(allowed.is_empty());
            assert!(record.rules().is_empty());
            assert!(!scratch.0.join(settings::LOCAL_FILE).exists());
        }
    }
}

fn journal_result(path: &Path, id: &str) -> serde_json::Value {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|row| row["message"]["content"][0]["tool_use_id"] == id)
        .unwrap()
}

/// web-prompt-choices-120x40.json, including w9-e7-nomatch.
#[test]
fn web_prompt_choices() {
    let url = "https://127.0.0.1:19131/page.html";
    for other_host in [false, true] {
        let mut policy = Policy::default();
        let id = if other_host {
            policy.allow(
                Rule::parse("WebFetch(domain:example.com)").unwrap(),
                permission::Source::User,
            );
            "toolu_c08_090754"
        } else {
            "toolu_c08_090751"
        };
        let fetch = tool_call(
            id,
            "WebFetch",
            serde_json::json!({"url":url,"prompt":"Summarize the page."}),
        );
        let searches = [
            ("toolu_c08_090752", "c08 probe query", "Search done."),
            ("toolu_c08_090753", "c08 second query", "Search again done."),
        ];
        let mut turns = vec![vec![fetch.clone()], text("Second answer.")];
        for (id, query, reply) in searches {
            let call = tool_call(id, "WebSearch", serde_json::json!({"query":query}));
            turns.extend([vec![call], text(reply)]);
        }
        let mut boot = Boot::default();
        let scratch = Scratch::new("web-choices");
        let (mut shell, record) = offline_shell(&mut boot, turns, policy, &scratch.0);
        shell.enter("Fetch the page.");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        let screen = shell.screen();
        assert_blinking(&screen[8], &format!("Fetch({url})"));
        assert_eq!(screen[28], " Fetch");
        assert_eq!(screen[29], " Ryuzi wants to fetch content from 127.0.0.1");
        assert_eq!(screen[32], format!(" url: {url}"));
        let no = "3. No, and tell Ryuzi what to do differently (esc)";
        let save = "   2. Yes, and don't ask again for 127.0.0.1";
        assert_eq!(screen[37], " ❯ 1. Yes");
        assert_eq!(screen[38], save);
        assert_eq!(screen[39], format!("   {no}"));
        if other_host {
            shell.key(Key::Esc);
        } else {
            shell.key(Key::Down);
            shell.key(Key::Down);
            let screen = shell.screen();
            assert_eq!(screen[37], "   1. Yes");
            assert_eq!(screen[38], save);
            assert_eq!(screen[39], format!(" ❯ {no}"));
            shell.key(Key::Enter);
        }
        shell.wait(|s| !s.conversation.busy());
        let screen = shell.screen();
        assert_eq!(screen[8], format!("● Fetch({url})"));
        assert_eq!(
            screen[9],
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?"
        );
        assert_eq!(screen[35], "");
        assert_eq!(screen[36], "─".repeat(WIDTH));
        assert_eq!(screen[37], "❯\u{a0}");
        assert_eq!(screen[38], "─".repeat(WIDTH));
        assert_eq!(screen[39], DEFAULT_FOOTER);
        assert_eq!(record.provider.requests().len(), 1);
        shell.prompt("Second prompt.");
        let screen = shell.screen();
        assert_eq!(screen[11], "❯ Second prompt.");
        assert_eq!(screen[13], "● Second answer.");
        assert!(screen[15].starts_with("✻ Worked for "));
        assert_eq!(
            record.provider.requests()[1].messages[1..],
            [
                Message::AssistantBlocks(vec![fetch]),
                Message::UserBlocks(vec![
                    Content::ToolResult(ToolResult::not_run(id, REJECTION)),
                    Content::Text("[Request interrupted by user for tool use]\n".into()),
                ]),
                user("Second prompt."),
            ]
        );
        assert!(record.rules().is_empty());
        let file = scratch.0.join(settings::LOCAL_FILE);
        assert!(!file.exists());
        if other_host {
            continue;
        }

        shell.enter("Search the web.");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        shell.key(Key::Down);
        let screen = shell.screen();
        assert_eq!(screen[17], "❯ Search the web.");
        assert_blinking(&screen[19], "Web Search(\"c08 probe query\")");
        // ADR 0057 adds the destination row and replaces the hosted search.
        let rows: Vec<_> = bird_search_prompt(1)
            .iter()
            .map(|row| row.replace("garden birds", "c08 probe query"))
            .collect();
        assert_eq!(screen[27..], rows);
        shell.key(Key::Enter);
        for (i, (id, query, reply)) in searches.into_iter().enumerate() {
            if i == 1 {
                shell.enter("Search again.");
            }
            shell.wait(|s| !s.conversation.busy() || s.conversation.panel(WIDTH).is_some());
            assert!(shell.conversation.panel(WIDTH).is_none());
            assert_eq!(record.rules(), ["WebSearch"]);
            let requests = record.provider.requests();
            assert_eq!(requests.len(), 4 + i * 2);
            let messages = &requests.last().unwrap().messages;
            let call = tool_call(id, "WebSearch", serde_json::json!({"query":query}));
            assert_eq!(
                messages[messages.len() - 2],
                Message::AssistantBlocks(vec![call])
            );
            assert_eq!(record.ran()[i], query);
            assert!(matches!(messages.last(), Some(Message::UserBlocks(blocks))
                if matches!(&blocks[..], [Content::ToolResult(result)]
                    if result.tool_use_id == id && result.content.contains("No results were found."))));
            let screen = shell.screen();
            let at = 19 + 9 * i;
            if i == 1 {
                assert_eq!(screen[26], "❯ Search again.");
            }
            assert_eq!(screen[at], format!("● Web Search(\"{query}\")"));
            assert_eq!(screen[at + 1], "  ⎿ \u{a0}Did 1 search");
            assert_eq!(screen[at + 3], format!("● {reply}"));
            assert!(screen[at + 5].starts_with("✻ Worked for "));
            assert_eq!(screen[39], DEFAULT_FOOTER);
            assert_eq!(
                std::fs::read_to_string(&file).unwrap(),
                "{\n  \"permissions\": {\n    \"allow\": [\n      \"WebSearch\"\n    ]\n  }\n}\n"
            );
        }
    }
}

#[test]
#[cfg(windows)]
fn batch_no_escape() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/batch-no-escape-120x40.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let ids = &case["expect"]["assistant"];
        let first = ids[0].as_str().unwrap();
        let second = ids[1].as_str().unwrap();
        let calls = vec![
            write_call(first, r"D:\p\ws\first.txt", "FIRST_WRITE\n"),
            write_call(second, r"D:\p\ws\second.txt", "SECOND_WRITE\n"),
        ];
        let scratch = Scratch::new("batch-no");
        let path = scratch.0.join("session.jsonl");
        let mut boot = Boot::default();
        let turns = vec![calls.clone(), text("BATCH_DONE"), text("BATCH_EXTRA")];
        let (mut shell, record) = journal_shell(&mut boot, turns, Policy::default(), None, &path);
        shell.enter("BATCH_REFUSAL");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        let screen = shell.screen();
        assert_eq!(screen[6], "❯ BATCH_REFUSAL");
        assert_blinking(&screen[8], "Write(first.txt)");
        assert_blinking(&screen[10], "Write(second.txt)");
        let rows = file_prompt(
            "Create file",
            "first.txt",
            &["  1 FIRST_WRITE"],
            "Do you want to create first.txt?",
            &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
            0,
        );
        assert_eq!(screen[26..], rows);
        if case["keys"][0] == "Escape" {
            shell.key(Key::Esc);
        } else {
            shell.key(Key::Down);
            shell.key(Key::Down);
            shell.key(Key::Enter);
        }
        shell.wait(|s| !s.conversation.busy() || s.conversation.panel(WIDTH).is_some());
        assert!(shell.conversation.panel(WIDTH).is_none());
        check_rows(&shell, &fixture["steps"][1]);
        let screen = shell.screen();
        assert_eq!(screen[8], "● Write(first.txt)");
        assert_eq!(screen[36], "─".repeat(WIDTH));
        assert_eq!(screen[38], "─".repeat(WIDTH));
        assert_eq!(screen[39], DEFAULT_FOOTER);
        assert_eq!(record.provider.requests().len(), 1);
        shell.prompt("BATCH_NEXT");
        check_rows(&shell, &fixture["steps"][2]);
        assert!(record.files.lock().unwrap().is_empty());
        assert!(record.rules().is_empty());
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[1].messages[1..],
            [
                Message::AssistantBlocks(calls),
                Message::UserBlocks(vec![
                    Content::ToolResult(ToolResult::not_run(first, REJECTION)),
                    Content::ToolResult(ToolResult::not_run(second, REJECTION)),
                    Content::Text("[Request interrupted by user for tool use]\n".into()),
                ]),
                user("BATCH_NEXT"),
            ]
        );
        for id in [first, second] {
            let row = journal_result(&path, id);
            assert_eq!(row["toolUseResult"], "User rejected tool use");
            assert_eq!(row["toolDenialKind"], "user-rejected");
            assert_eq!(row["toolDenialBeforeRun"], true);
            assert!(row.get("permissionDecision").is_none());
        }
    }
}

const RUNNING: &str = "echo FIRST_RUNNING; sleep 8; echo FIRST_LATE";

#[test]
#[cfg(windows)]
fn batch_running_interrupt() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/batch-running-interrupt-120x40.json"
    ))
    .unwrap();
    let calls = vec![
        bash_call("toolu_bri_1", RUNNING, "FIRST_RUNNING"),
        write_call("toolu_bri_2", r"D:\p\ws\second.txt", "SECOND_WRITE\n"),
    ];
    let mut boot = Boot::default();
    let scratch = Scratch::new("batch-running");
    let turns = vec![calls.clone(), text("BATCH_DONE"), text("BATCH_EXTRA")];
    let (mut shell, record) = offline_shell(&mut boot, turns, allow_bash(), &scratch.0);
    let steps = shell.conversation.hold_steps();
    shell.enter("BATCH_ACTIVE");
    let resume = at_step(&steps, ToolStep::Running);
    drop(steps);
    shell.tick(Instant::now());
    let (cancel, _) = shell.conversation.turn_control();
    for seconds in [3, 7] {
        *cancel.foreground() = Some(tools::bash::Foreground {
            call: "toolu_bri_1".into(),
            started: Instant::now() - Duration::from_secs(seconds),
            lines: 2,
            requested: None,
        });
        let screen = shell.screen();
        assert_eq!(screen[6], "❯ BATCH_ACTIVE");
        // Both elapsed times are observations. Ryuzi samples them together.
        assert_blinking(
            &screen[8],
            &format!("Running 1 shell command · {seconds}s…"),
        );
        assert_eq!(
            screen[9],
            format!("  ⎿  $ {RUNNING} ({seconds}s · 2 lines)")
        );
        assert_blinking(&screen[11], "Write(second.txt)");
        assert_eq!(screen[12], "     (ctrl+b to run in background)");
        assert!(screen[34].contains("Working…"));
        assert_eq!(screen[39], "  ⏸ manual mode on · esc to interrupt");
        assert!(shell.conversation.panel(WIDTH).is_none());
    }
    *cancel.foreground() = None;
    resume.send(()).unwrap();
    shell.wait(|s| s.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert_eq!(screen[8], "  Ran 1 shell command");
    assert_blinking(&screen[10], "Write(second.txt)");
    let rows = file_prompt(
        "Create file",
        "second.txt",
        &["  1 SECOND_WRITE"],
        "Do you want to create second.txt?",
        &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
        0,
    );
    assert_eq!(screen[26..], rows);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    check_rows(&shell, &fixture["steps"][3]);
    assert_eq!(shell.screen()[39], DEFAULT_FOOTER);
    assert_eq!(record.provider.requests().len(), 1);
    shell.prompt("BATCH_NEXT");
    check_rows(&shell, &fixture["steps"][4]);
    assert_eq!(record.ran(), [RUNNING]);
    assert!(record.rules().is_empty());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let stdout = "FIRST_RUNNING\nFIRST_LATE";
    assert_eq!(
        requests[1].messages[1..],
        [
            Message::AssistantBlocks(calls),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::ran("toolu_bri_1", stdout, Some(false))),
                Content::ToolResult(ToolResult::not_run("toolu_bri_2", REJECTION)),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ]),
            user("BATCH_NEXT"),
        ]
    );
    let path = scratch.0.join("session.jsonl");
    let bash = journal_result(&path, "toolu_bri_1");
    assert_eq!(
        bash["permissionDecision"],
        fixture["expected"]["transcript"][0]["permissionDecision"]
    );
    assert_eq!(bash["toolUseResult"]["stdout"], stdout);
    assert_eq!(bash["toolUseResult"]["stderr"], "");
    assert_eq!(bash["toolUseResult"]["interrupted"], false);
    let write = journal_result(&path, "toolu_bri_2");
    assert_eq!(write["toolUseResult"], "User rejected tool use");
    assert_eq!(write["toolDenialBeforeRun"], true);
    assert_eq!(write["toolDenialKind"], "user-rejected");
    assert!(write.get("permissionDecision").is_none());
}
