//! Foreground replays of the interactive Agent calls. The comparator backgrounds
//! even explicit false, so its launch notices and management screens are omitted.

use super::*;
use crate::application::tools::{self, search};
use serde_json::Value;

struct Offline {
    ran: Arc<Mutex<Vec<String>>>,
    files: Files,
}

impl Effects for Offline {
    fn agent_output(&mut self, id: &str, _: &Path, _: &str) -> Result<PathBuf, String> {
        Ok(PathBuf::from(format!(r"D:\t\{id}.output")))
    }

    fn has_shell(&self) -> bool {
        true
    }

    fn bash(
        &mut self,
        shell: &tools::ShellCommand<'_>,
        _: &tools::Cancel,
    ) -> Result<tools::ShellRun, String> {
        self.ran.lock().unwrap().push(shell.command.into());
        Ok(tools::ShellRun {
            output: shell.command.strip_prefix("echo ").unwrap_or("").into(),
            code: Some(0),
            ..Default::default()
        })
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        file(&self.files, path).ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        let bytes = self.read(path)?;
        Ok((bytes.len() as u64, Box::new(io::Cursor::new(bytes))))
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        put_file(&self.files, path, content);
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        file(&self.files, path).is_some()
    }

    fn is_dir(&self, _: &Path) -> bool {
        false
    }

    fn resolved(&self, _: &Path) -> Option<PathBuf> {
        None
    }

    fn find_files(&mut self, _: &search::FileQuery) -> Result<Vec<search::Found>, String> {
        unreachable!()
    }

    fn search(&mut self, _: &search::LineQuery) -> Result<Vec<search::FileHits>, String> {
        unreachable!()
    }
}

fn agent_shell(boot: &mut Boot, provider: Recording, policy: Policy) -> (Shell<'_>, ToolRecord) {
    let ran = Arc::default();
    let files = Files::default();
    let effects: Box<dyn Effects + Send> = Box::new(Offline {
        ran: Arc::clone(&ran),
        files: files.clone(),
    });
    let mut actions = Actions::new(policy, read_places(), effects).interactive();
    actions.enable_agents(&Default::default(), Vec::new(), None);
    let record = ToolRecord {
        provider: provider.shared(),
        judgement: actions.judgement(),
        ran,
        rules: Default::default(),
        files,
        ended: Default::default(),
    };
    let saved = record.rules.clone();
    let conversation = talk(chat(std::slice::from_ref(&record.provider)))
        .0
        .with_actions(
            Arc::new(Mutex::new(actions)),
            Box::new(move |rule| saved.lock().unwrap().push(rule.text())),
        );
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    (shell, record)
}

fn queued(tool: &Value) -> Vec<Content> {
    vec![tool_call(
        tool["id"].as_str().unwrap(),
        tool["name"].as_str().or(tool["tool"].as_str()).unwrap(),
        tool["input"].clone(),
    )]
}

fn result(request: &Request, id: &str) -> String {
    let Some(Message::UserBlocks(blocks)) = request.messages.last() else {
        panic!("{:?}", request.messages);
    };
    let Content::ToolResult(result) = &blocks[0] else {
        panic!("{blocks:?}");
    };
    assert_eq!(result.tool_use_id, id);
    result.content.clone()
}

#[test]
fn subagent_run() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/background/subagent-run-120x40.json"
    ))
    .unwrap();
    for run in fixture["launches"].as_array().unwrap() {
        let queue = &run["queue"];
        let agent = &queue[0]["queuedToolUse"];
        // Replay the two replies in their recorded roles, with the child first.
        let child = queue[2]["text"].as_str().unwrap();
        let main = queue[1]["text"].as_str().unwrap();
        let turns = vec![queued(agent), text(child), text(main)];
        let mut boot = Boot::default();
        let (mut shell, record) =
            agent_shell(&mut boot, anthropic().turns(turns), Policy::default());
        let steps = &run["steps"];
        let steps_rx = shell.conversation.hold_steps();
        shell.enter(steps[3]["input"]["text"].as_str().unwrap());
        let resume = at_step(&steps_rx, ToolStep::Running);
        shell.tick(Instant::now());
        let rows = &steps[6]["rows"];
        assert_eq!(shell.screen()[6], rows["6"]);
        let title = rows["8"].as_str().unwrap().strip_prefix("● ").unwrap();
        assert_blinking(&shell.screen()[8], title);
        drop(steps_rx);
        resume.send(()).unwrap();
        shell.wait(|s| !s.conversation.busy());
        let requests = record.provider.requests();
        assert_eq!(
            requests[0].tools[0].name,
            run["requests"][1]["toolsOffered"][0]
        );
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[1].messages, [user("Say the word SUB_ALPHA.")]);
        assert!(!requests[1].tools.iter().any(|tool| tool.name == "Agent"));
        assert!(result(&requests[2], "toolu_sa_tr_1").contains(child));
        let screen = shell.screen();
        assert_eq!(screen[8], rows["8"]);
        assert!(screen[9].ends_with(child));
        assert_eq!(screen[11], steps[8]["rows"]["11"]);
        shell.key(Key::CtrlO);
        let detailed = shell.screen();
        assert_eq!(detailed[8], rows["8"]);
        assert_eq!(detailed[9], screen[9]);
        assert_eq!(detailed[11].trim(), agent["input"]["prompt"]);
        assert!(detailed[13].ends_with(&requests[1].model));
        shell.key(Key::CtrlO);
        assert_eq!(shell.screen()[8..12], screen[8..12]);
    }
}

#[test]
fn subagent_bash() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/background/subagent-bash-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let queue = &run["queue"];
    let turns = vec![
        queued(&queue[0]["queuedToolUse"]),
        queued(&queue[2]["queuedToolUse"]),
        text(queue[3]["text"].as_str().unwrap()),
        text(queue[4]["text"].as_str().unwrap()),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = agent_shell(&mut boot, anthropic().turns(turns), Policy::default());
    let steps = &run["steps"];
    shell.prompt(steps[3]["input"]["text"].as_str().unwrap());
    assert_eq!(record.ran(), ["echo sub-one"]);
    for step in [7, 10] {
        let screen = shell.screen();
        let rows = &steps[step]["rows"];
        assert_eq!(screen[6], rows["6"]);
        assert_eq!(screen[8], rows["8"]);
        assert_eq!(screen[11], rows["17"]);
        if step == 7 {
            shell.key(Key::Enter);
        }
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(
        result(&requests[2], "toolu_sa_tp_bash"),
        run["requests"][4]["messages"][3]["blocks"][0]["content"]
    );
    assert!(result(&requests[3], "toolu_sa_tp_1").contains("SUB_PERM_DONE"));
}

#[test]
fn subagent_bash_prompt() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/subagent-bash-prompt-120x40.json"
    ))
    .unwrap();
    let queue = &fixture["queues"]["bash"];
    let turns = vec![
        queued(&queue[0]),
        queued(&queue[2]),
        text(queue[3]["text"].as_str().unwrap()),
        text(queue[4]["text"].as_str().unwrap()),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = agent_shell(&mut boot, anthropic().turns(turns), Policy::default());
    let steps = &fixture["steps"];
    shell.enter(steps[0]["input"]["text"].as_str().unwrap());
    shell.wait(|s| s.conversation.panel(WIDTH).is_some() || !s.conversation.busy());
    let screen = shell.screen();
    let rows = &steps[0]["rows"];
    for row in [6, 8, 27, 28, 31] {
        assert_eq!(screen[row], rows[row.to_string()]);
    }
    assert_eq!(screen[9], "  ⎿  Bash(mkdir probe-dir-4)");
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 2);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.ran(), ["mkdir probe-dir-4"]);
    assert!(record.rules().is_empty());
    assert_eq!(shell.screen()[11], steps[1]["rows"]["17"]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[1].messages, [user("Run mkdir probe-dir-4.")]);
    assert_eq!(
        result(&requests[2], "toolu_pm_aa_bash"),
        tools::bash::NO_OUTPUT
    );
    assert!(result(&requests[3], "toolu_pm_aa_1").contains("SUB_ASK_DONE"));
}

#[test]
fn subagent_write_modes() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/subagent-write-modes-120x40.json"
    ))
    .unwrap();
    let path = r"D:\p\ws\sub-note.txt";
    for case in fixture["cases"].as_array().unwrap() {
        let mode = case["argv"][1].as_str().unwrap();
        let expect = &case["expect"];
        let mut queue = fixture["queues"][mode].clone();
        queue[2]["input"]["file_path"] = path.into();
        let turns = vec![
            queued(&queue[0]),
            queued(&queue[2]),
            text(queue[3]["text"].as_str().unwrap()),
            text(queue[4]["text"].as_str().unwrap()),
        ];
        let mut policy = Policy::default();
        policy.mode = match mode {
            "acceptEdits" => Mode::AcceptEdits,
            "plan" => Mode::Plan,
            _ => unreachable!(),
        };
        let mut boot = Boot::default();
        let (mut shell, record) = agent_shell(&mut boot, anthropic().turns(turns), policy);
        let first = &fixture["steps"][0];
        shell.enter(first["input"]["text"].as_str().unwrap());
        shell.wait(|s| s.conversation.panel(WIDTH).is_some() || !s.conversation.busy());
        let screen = shell.screen();
        assert_eq!(screen[6], first["rows"]["6"]);
        assert_eq!(screen[8], first["rows"]["8"]);
        assert_eq!(
            shell.conversation.panel(WIDTH).is_some(),
            expect["question"]
        );
        if mode == "plan" {
            for row in [27, 28, 31, 34] {
                assert_eq!(screen[row], fixture["questions"]["plan"][row.to_string()]);
            }
            assert!(record.file(path).is_none());
        }
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(shell.screen()[11], fixture["outcomes"][mode]["17"]);
        assert!(record.rules().is_empty());
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 4);
        let expected = &expect["fifthRequestToolResult"];
        let write = result(&requests[2], expected["tool_use_id"].as_str().unwrap());
        if mode == "plan" {
            assert!(write.starts_with(expected["content"].as_str().unwrap()));
            assert!(record.files.lock().unwrap().is_empty());
        } else {
            assert!(write.contains(path));
            assert_eq!(record.file(path).unwrap(), expect["subNoteTxtBytesUtf8"]);
        }
        assert!(result(&requests[3], queue[0]["id"].as_str().unwrap()).contains("SUB_WRITE_DONE"));
    }
}

#[test]
fn subagent_escape() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/background/subagent-escape-120x40.json"
    ))
    .unwrap();
    // Run 1 holds the main continuation after the agent has answered. Run 2
    // needs a concurrent agent that outlives the first main Turn.
    let run = &fixture["launches"][0];
    let queue = &run["queue"];
    let turns = vec![
        queued(&queue[0]["queuedToolUse"]),
        text(queue[2]["text"].as_str().unwrap()),
    ];
    let (provider, gate) = anthropic().turns(turns).gated(&["ok"]);
    let mut boot = Boot::default();
    let (mut shell, record) = agent_shell(&mut boot, provider, Policy::default());
    let steps = &run["steps"];
    shell.enter(steps[3]["input"]["text"].as_str().unwrap());
    shell.wait(|_| record.provider.requests().len() == 3);
    assert_eq!(shell.screen()[8], steps[5]["rows"]["8"]);
    shell.key(Key::Esc);
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.screen()[8], steps[8]["rows"]["8"]);
    assert!(shell.screen()[11].contains("Interrupted"));
    let next = steps[9]["input"]["text"].as_str().unwrap();
    shell.prompt(next);
    let screen = shell.screen();
    assert!(screen.iter().any(|line| line == &steps[13]["rows"]["19"]));
    assert!(screen.iter().any(|line| line == &steps[13]["rows"]["21"]));
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    let messages = &requests[3].messages;
    assert_eq!(messages.last(), Some(&user(next)));
    let marker = &run["requests"][4]["messages"][3]["blocks"][1]["text"];
    assert!(messages.iter().any(|message| {
        matches!(message, Message::UserBlocks(blocks)
            if blocks.contains(&Content::Text(marker.as_str().unwrap().into())))
    }));
}

#[test]
fn subagent_detailed_transcript() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/background/subagent-detailed-transcript-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let scripts = &run["provider"]["scripts"];
    let model = fixture["argv"][1].as_str().unwrap();
    let (provider, gate) = Recording::new("anthropic", "Anthropic", &[model], Some(model))
        .turns(vec![
            queued(&scripts[0]["toolUse"]),
            text(scripts[1]["text"].as_str().unwrap()),
        ])
        .gated(&[scripts[2]["text"].as_str().unwrap()]);
    let mut boot = Boot::default();
    let (mut shell, record) = agent_shell(&mut boot, provider, Policy::default());
    let steps = &run["steps"];
    shell.enter(steps[0]["input"][0]["text"].as_str().unwrap());
    shell.wait(|_| record.provider.requests().len() == 3);
    shell.tick(Instant::now());
    let requests = record.provider.requests();
    assert!(result(&requests[1], "toolu_ag_exp_1").contains("Async agent launched"));
    assert_eq!(requests[2].messages, [user("Say SUB_EXPAND.")]);
    for step in [0, 1, 2] {
        if step > 0 {
            shell.key(Key::CtrlO);
        }
        let screen = shell.screen();
        let rows = &steps[step]["rows"];
        assert_eq!(screen[8], rows["8"]);
        if step == 1 {
            assert_eq!(screen[9], rows["9"]);
            assert_eq!(screen[10], rows["10"]);
            assert_eq!(
                screen[11],
                rows["11"].as_str().unwrap().replace("{pad7}", "       ")
            );
            assert_eq!(screen[13].trim(), format!("01:05 PM {model}"));
            assert_eq!(screen[14], rows["14"]);
            assert_eq!(screen[39], view::DETAILED_FOOTER);
        } else {
            assert_eq!(screen[9], "  ⎿ \u{a0}Backgrounded agent (ctrl+o to expand)");
            assert_eq!(screen[11], rows["11"]);
        }
    }
    drop(gate);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    let requests = record.provider.requests();
    assert!(
        matches!(requests[3].messages.last(), Some(Message::User(note))
        if note.contains("SUB_EXPAND done") && note.contains("toolu_ag_exp_1"))
    );
}
