use super::*;
use serde_json::{json, Value};

fn launch<'a>(
    boot: &'a mut Boot,
    workspace: &Path,
    name: &str,
    permissions: permission::Launch,
) -> (Shell<'a>, Arc<Recording>) {
    let call = tool_call("load", "Skill", json!({"skill":name}));
    with_turns(
        boot,
        workspace,
        permissions,
        vec![vec![call], text("Done.")],
    )
}

fn with_turns<'a>(
    boot: &'a mut Boot,
    workspace: &Path,
    permissions: permission::Launch,
    turns: Vec<Vec<Content>>,
) -> (Shell<'a>, Arc<Recording>) {
    let provider = anthropic().turns(turns).shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    chat.set_context(crate::domain::context::Context {
        environment: Some("Workspace".into()),
        ..Default::default()
    });
    let mut shell = contribution_shell(boot, talk(chat).0, workspace, vec![]);
    let shared = shell_actions(
        workspace,
        &permissions,
        &[],
        &cli::Reopen::New,
        None,
        shell.skills.as_ref(),
    );
    let root = workspace.to_owned();
    shell.conversation = shell.conversation.with_actions(
        shared,
        Box::new(move |rule| {
            settings::add_local_allow_rule(&root, rule).unwrap();
        }),
    );
    let writer = Writer::create(
        workspace.join("session.jsonl"),
        workspace,
        Entrypoint::Shell,
    );
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    (shell, provider)
}

#[test]
fn wiring_contributed_names_run_as_skills() {
    for name in ["test", "setup"] {
        let workspace = Scratch::new(name);
        let path = workspace
            .0
            .join(".ryuzi/skills")
            .join(name)
            .join("SKILL.md");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            "---\ndescription: Check the draft\n---\nReview the draft.",
        )
        .unwrap();
        let mut boot = Boot::default();
        let (mut shell, provider) = with_turns(
            &mut boot,
            &workspace.0,
            Default::default(),
            vec![text("Done.")],
        );
        shell.enter(&format!("/{name}"));
        shell.wait(|s| !provider.requests().is_empty() && !s.conversation.busy());
        assert!(matches!(
            provider.requests()[0].messages[0],
            Message::ExpandedPrompt { .. }
        ));
    }
}

#[test]
fn compact_skill_slash_only_keeps_the_environment_without_a_restore_row() {
    let (workspace, _) = skill_workspace("compact-slash");
    let mut boot = Boot::default();
    let (mut shell, provider) = with_turns(
        &mut boot,
        &workspace.0,
        Default::default(),
        vec![
            text("Done."),
            text("<summary>Done.</summary>"),
            text("After."),
        ],
    );
    shell.enter("/p29-skill slash-only");
    shell.wait(|s| !provider.requests().is_empty() && !s.conversation.busy());
    shell.prompt("/compact");
    assert!(!shell.screen().join("\n").contains("Skills restored"));
    shell.prompt("Next.");
    let requests = provider.requests();
    assert!(matches!(
        requests[0].messages[0],
        Message::ExpandedPrompt { .. }
    ));
    assert!(matches!(requests[2].messages[0], Message::Summary(_)));
    let listing = shell.skills.as_ref().unwrap().catalog.skill_listing();
    let environment = requests[2].context.environment.as_ref().unwrap();
    assert!(environment.starts_with(&format!("Workspace\n\n{listing}\n\nThe following deferred")));
    assert!(!environment.contains("slash-only"));
}

#[test]
fn compact_skill_batch_keeps_first_load_order_and_latest_arguments() {
    let (workspace, file) = skill_workspace("compact-batch");
    let second = workspace.0.join(".ryuzi/skills/another/SKILL.md");
    std::fs::create_dir_all(second.parent().unwrap()).unwrap();
    std::fs::write(&second, "Second body.").unwrap();
    let mut boot = Boot::default();
    let (mut shell, provider) = with_turns(
        &mut boot,
        &workspace.0,
        Default::default(),
        vec![
            vec![
                tool_call("a", "Skill", json!({"skill":"p29-skill","args":"old"})),
                tool_call("b", "Skill", json!({"skill":"another"})),
            ],
            vec![tool_call(
                "c",
                "Skill",
                json!({"skill":"p29-skill","args":"new"}),
            )],
            text("Done."),
            text("<summary>Done.</summary>"),
            text("After."),
        ],
    );
    shell.prompt("Load them.");
    std::fs::write(file, "Changed on disk.").unwrap();
    shell.prompt("/compact");
    let rows = shell.screen();
    shell.prompt("Next.");
    let requests = provider.requests();
    let Message::UserBlocks(batch) = &requests[1].messages[2] else {
        panic!()
    };
    let Message::UserBlocks(latest) = &requests[2].messages[4] else {
        panic!()
    };
    let (Content::Text(first), Content::Text(second)) = (&latest[1], &batch[3]) else {
        panic!()
    };
    assert!(first.ends_with("The original skill. new\n"));
    let environment = requests[4].context.environment.as_ref().unwrap();
    assert!(environment.contains(&format!(
        "Skill: p29-skill\n\n{first}\nSkill: another\n\n{second}\n\nWorkspace"
    )));
    assert_eq!(environment.matches("Skill: p29-skill").count(), 1);
    assert!(rows
        .iter()
        .any(|r| r == "  ⎿  Skills restored (p29-skill, another)"));
}

#[test]
fn compact_skill_again_retains_one_copy_in_later_requests() {
    let (workspace, _) = skill_workspace("compact-again");
    let mut boot = Boot::default();
    let (mut shell, provider) = with_turns(
        &mut boot,
        &workspace.0,
        Default::default(),
        vec![
            vec![tool_call(
                "a",
                "Skill",
                json!({"skill":"p29-skill","args":"kept"}),
            )],
            text("Done."),
            text("<summary>First.</summary>"),
            text("After."),
            text("<summary>Second.</summary>"),
            text("Again."),
            text("Later."),
        ],
    );
    for prompt in [
        "Load.", "/compact", "After.", "/compact", "Again.", "Later.",
    ] {
        shell.prompt(prompt);
    }
    let requests = provider.requests();
    let block = requests[5].context.environment.as_ref().unwrap();
    assert_eq!(block.matches("The original skill. kept").count(), 1);
    for i in [3, 4, 6] {
        assert_eq!(requests[i].context.environment.as_ref().unwrap(), block);
    }
}

// fixtures/extensions/skill-tool-and-slash-120x40.json, sk-tty-call.
#[test]
fn interactive_request_offers_skill() {
    let (workspace, _) = skill_workspace("skill-offer");
    let mut boot = Boot::default();
    let permissions = permission::Launch {
        deny: Rule::list("Skill(other)"),
        ..Default::default()
    };
    let (mut shell, provider) = launch(&mut boot, &workspace.0, "p29-skill", permissions);
    shell.prompt("Load it.");
    let requests = provider.requests();
    let offered = &requests[0].tools;
    assert!(offered.iter().any(|t| t.name == "AskUserQuestion"));
    let skill = crate::application::tools::TOOLS
        .iter()
        .find(|t| t.name == "Skill")
        .unwrap();
    assert!(offered.contains(skill));
    let listing = shell.skills.as_ref().unwrap().catalog.skill_listing();
    assert!(!listing.is_empty());
    assert!(requests[0]
        .context
        .environment
        .as_ref()
        .unwrap()
        .contains(&listing));
    assert!(
        matches!(requests[1].messages.last(), Some(Message::UserBlocks(blocks))
        if matches!(&blocks[..], [Content::ToolResult(_), Content::Text(body)] if body.contains("The original skill.")))
    );
}

fn reloaded(manual: bool) {
    let (workspace, old) = skill_workspace(if manual { "skill-reload" } else { "skill-idle" });
    let mut boot = Boot::default();
    let (mut shell, provider) = launch(&mut boot, &workspace.0, "fresh", Default::default());
    std::fs::remove_file(old).unwrap();
    let new = workspace.0.join(".ryuzi/skills/fresh/SKILL.md");
    std::fs::create_dir_all(new.parent().unwrap()).unwrap();
    std::fs::write(
        new,
        "---\ndescription: Fresh description\n---\nNew instructions.\n",
    )
    .unwrap();
    if manual {
        shell.enter("/reload-skills");
    }
    shell.wait(|s| {
        !s.checking_skills() && s.skills.as_ref().unwrap().catalog.find("fresh").is_some()
    });
    shell.prompt("Load it.");
    let requests = provider.requests();
    let environment = requests[0].context.environment.as_ref().unwrap();
    assert!(
        environment.contains("The Skill tool can load these skills:\n\n- fresh: Fresh description")
    );
    assert!(!environment.contains("p29-skill"));
    assert!(
        matches!(requests[1].messages.last(), Some(Message::UserBlocks(blocks))
        if matches!(&blocks[..], [Content::ToolResult(_), Content::Text(body)] if body.contains("New instructions.")))
    );
}

#[test]
fn manual_reload_lists_and_loads_the_new_skill() {
    reloaded(true);
}

#[test]
fn idle_reload_lists_and_loads_the_new_skill() {
    reloaded(false);
}

#[test]
fn resumed_skill_shows_the_load_without_instructions() {
    let (workspace, _) = skill_workspace("skill-resume");
    let mut boot = Boot::default();
    let (mut shell, _) = launch(&mut boot, &workspace.0, "p29-skill", Default::default());
    shell.prompt("Load it.");
    drop(shell);
    let (resumed, _) = journal_shell(
        &mut boot,
        vec![],
        Policy::default(),
        None,
        &workspace.0.join("session.jsonl"),
    );
    let rows = resumed.screen();
    assert!(rows
        .windows(2)
        .any(|pair| pair == ["● Skill(p29-skill)", "  ⎿ \u{a0}Loaded skill"]));
    assert!(rows.iter().all(|row| !row.contains("The original skill.")));
}

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/extensions/skill-allowed-tools-question-120x40.json"
    ))
    .unwrap()
}

fn workspace(label: &str) -> Scratch {
    let workspace = Scratch::new(label);
    let path = ".claude/skills/q-skill/SKILL.md";
    let file = workspace.0.join(path.replace(".claude", ".ryuzi"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        file,
        fixture()["contributions"]["workspace"][path]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    workspace
}

fn repeated<'a>(boot: &'a mut Boot, workspace: &Path) -> (Shell<'a>, Arc<Recording>) {
    let call = |id| vec![tool_call(id, "Skill", json!({"skill":"q-skill"}))];
    with_turns(
        boot,
        workspace,
        Default::default(),
        vec![
            call("toolu_s2_q_1"),
            text("Q-FIRST-DONE"),
            call("toolu_s2_q_3"),
            text("Q-SECOND-DONE"),
        ],
    )
}

fn submit(shell: &mut Shell, prompt: &str) -> bool {
    shell.enter(prompt);
    shell.wait(|s| !s.conversation.busy() || s.conversation.panel(WIDTH).is_some());
    shell.conversation.panel(WIDTH).is_some()
}

#[test]
fn nested_skill_survives_reload_and_asks_on_the_next_turn() {
    let workspace = Scratch::new("nested-skill");
    let file = workspace.0.join("sub/file.txt");
    let skill = workspace.0.join("sub/.ryuzi/skills/nearby/SKILL.md");
    std::fs::create_dir_all(skill.parent().unwrap()).unwrap();
    std::fs::write(&file, "A file.").unwrap();
    std::fs::write(
        skill,
        "---\ndescription: Nearby skill\nallowed-tools: Bash\n---\nNearby body.\n",
    )
    .unwrap();
    let mut boot = Boot::default();
    let (mut shell, provider) = with_turns(
        &mut boot,
        &workspace.0,
        Default::default(),
        vec![
            vec![tool_call("read", "Read", json!({"file_path":file}))],
            text("Read it."),
            vec![tool_call("load", "Skill", json!({"skill":"nearby"}))],
            text("Loaded it."),
            text("Invoked it."),
        ],
    );
    shell.prompt("Read the file.");
    assert!(matches!(provider.requests()[1].messages.last(),
        Some(Message::System(text)) if text.contains("- nearby: Nearby skill")));
    assert!(shell
        .screen()
        .iter()
        .all(|row| !row.contains("Skills were found")));
    assert!(!json!(records(&workspace.0))
        .to_string()
        .contains("Nearby skill"));
    shell.enter("/reload-skills");
    shell.wait(|s| !s.checking_skills());
    assert!(shell
        .skills
        .as_ref()
        .unwrap()
        .catalog
        .find("nearby")
        .is_some());
    assert!(submit(&mut shell, "Load it."));
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Use skill \"nearby\"?")));
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert!(matches!(provider.requests()[3].messages.last(),
        Some(Message::UserBlocks(blocks)) if matches!(blocks.last(), Some(Content::Text(text)) if text.contains("Nearby body."))));
    shell.enter("/nearby marker");
    shell.wait(|s| !s.checking_skills() && !s.conversation.busy());
    assert_eq!(provider.requests().len(), 5);
    assert!(matches!(provider.requests()[4].messages.last(),
        Some(Message::ExpandedPrompt { body, .. }) if body.contains("Nearby body.") && body.contains("marker")));
    shell.session_data = Some(workspace.0.join("data"));
    assert!(shell.clear("/clear".into()));
    assert!(shell
        .skills
        .as_ref()
        .unwrap()
        .catalog
        .find("nearby")
        .is_none());
}

fn records(workspace: &Path) -> Vec<Value> {
    std::fs::read_to_string(workspace.join("session.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn result(records: &[Value], id: &str) -> Value {
    records
        .iter()
        .find(|r| r["message"]["content"][0]["tool_use_id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn s2_question() {
    let workspace = workspace("s2-question");
    let mut boot = Boot::default();
    let (mut shell, provider) = repeated(&mut boot, &workspace.0);
    let fixture = fixture();
    let steps = &fixture["launches"][0]["steps"];
    let ws = workspace.0.to_str().unwrap();
    let grep: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/grep-glob-default-mode-120x40.json"
    ))
    .unwrap();
    let shared = &grep["cases"][3]["steps"][0]["rows"];
    let question = |shell: &mut Shell, step: usize| {
        assert!(submit(
            shell,
            steps[step]["input"]["text"].as_str().unwrap()
        ));
        let rows = shell.screen();
        for (index, row) in steps[step]["rows"].as_object().unwrap() {
            let i = index.parse::<usize>().unwrap();
            if i < 26 {
                assert_eq!(rows[i], row.as_str().unwrap());
            }
        }
        for (i, row) in rows.iter().enumerate().skip(26) {
            let key = i.to_string();
            let expected = match i {
                26 => "─".repeat(WIDTH),
                29 | 33 | 38 => String::new(),
                30 | 32 => "╌".repeat(WIDTH),
                34 | 35 | 37 | 39 => shared[&key].as_str().unwrap().to_owned(),
                _ => steps[0]["rows"][&key]
                    .as_str()
                    .unwrap()
                    .replace("Claude", "Ryuzi")
                    .replace("{ws}", ws),
            };
            assert_eq!(row, &expected, "row {i}");
        }
    };
    question(&mut shell, 0);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    let rows = shell.screen();
    assert_eq!(rows[9], "  ⎿ \u{a0}Loaded skill");
    assert_eq!(rows[11], steps[1]["rows"]["11"]);
    let blocks = &fixture["expected"]["requests"][1]["messages[3]"]["content"];
    let id = blocks[0]["tool_use_id"].as_str().unwrap();
    let body = blocks[1]["text"]
        .as_str()
        .unwrap()
        .replace("{ws}", ws)
        .replace(".claude", ".ryuzi")
        .replace('\\', std::path::MAIN_SEPARATOR_STR);
    assert_eq!(
        provider.requests()[1].messages[1..],
        [
            Message::AssistantBlocks(vec![tool_call(id, "Skill", json!({"skill":"q-skill"}))]),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::ran(
                    id,
                    blocks[0]["content"].as_str().unwrap(),
                    None
                )),
                Content::Text(body.clone())
            ])
        ]
    );
    let log = records(&workspace.0);
    let loaded = result(&log, id);
    assert_eq!(
        loaded["permissionDecision"],
        json!({"decision":"accept","source":"user_temporary","grantScope":"once","reasonCode":"unknown"})
    );
    assert_eq!(
        loaded["toolUseResult"],
        json!({"success":true,"commandName":"q-skill"})
    );
    assert_eq!(loaded["toolResultScreened"], false);
    let companion = log.iter().find(|r| r["sourceToolUseID"] == id).unwrap();
    assert_eq!(companion["parentUuid"], loaded["uuid"]);
    assert_eq!(companion["message"]["content"][0]["text"], body);
    assert_eq!(companion["isMeta"], true);
    assert_eq!(companion["turnCompanion"], true);
    question(&mut shell, 2);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
}

#[test]
fn remember_skill_in_local_settings() {
    let workspace = workspace("s2-save");
    let mut boot = Boot::default();
    let (mut shell, provider) = repeated(&mut boot, &workspace.0);
    assert!(submit(&mut shell, "Load it."));
    shell.key(Key::Char('2'));
    shell.wait(|s| !s.conversation.busy());
    let saved: Value = serde_json::from_slice(
        &std::fs::read(workspace.0.join(".ryuzi/settings.local.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved["permissions"]["allow"], json!(["Skill(q-skill)"]));
    assert!(!submit(&mut shell, "Again."));
    let log = records(&workspace.0);
    assert_eq!(
        result(&log, "toolu_s2_q_1")["permissionDecision"],
        json!({"decision":"accept","source":"user_permanent","reasonCode":"unknown"})
    );
    assert_eq!(
        result(&log, "toolu_s2_q_3")["permissionDecision"],
        json!({"decision":"accept","source":"user_permanent","reasonType":"rule","ruleSource":"localSettings"})
    );
    for i in [1, 3] {
        assert!(
            matches!(provider.requests()[i].messages.last(),Some(Message::UserBlocks(b)) if matches!(&b[..],[Content::ToolResult(_),Content::Text(t)] if t.contains("Q_SKILL_BODY")))
        );
    }
}

#[test]
fn declining_a_skill_never_sends_the_body() {
    for key in [Key::Esc, Key::Char('3'), Key::Enter] {
        let workspace = workspace("s2-no");
        let mut boot = Boot::default();
        let (mut shell, provider) = launch(&mut boot, &workspace.0, "q-skill", Default::default());
        assert!(submit(&mut shell, "Load it."));
        if key == Key::Enter {
            shell.key(Key::Up);
            shell.key(Key::Tab);
            type_text(&mut shell, "Skip this.");
        }
        shell.key(key);
        shell.wait(|s| !s.conversation.busy());
        let log = records(&workspace.0);
        let rejected = result(&log, "load");
        assert_eq!(rejected["message"]["content"][0]["outcome"], "not-run");
        assert!(rejected.get("permissionDecision").is_none());
        assert!(!json!(log).to_string().contains("Q_SKILL_BODY"));
        let text = &rejected["message"]["content"][0]["content"];
        if key == Key::Enter {
            assert!(text.as_str().unwrap().ends_with("Skip this."));
            assert_eq!(provider.requests().len(), 2);
        } else {
            assert_eq!(text, crate::application::tools::REJECTED);
            assert_eq!(provider.requests().len(), 1);
            assert!(shell
                .screen()
                .iter()
                .any(|row| row == "  Did not run 1 call"));
        }
    }
}

#[test]
fn skill_allow_matches_only_the_listed_name() {
    for rule in [
        "Skill(q-skill)",
        "Skill",
        "Skill(q*)",
        "Skill(Q-skill)",
        "Skill(plugin:q-skill)",
    ] {
        let workspace = workspace("s2-exact");
        let mut boot = Boot::default();
        let permissions = permission::Launch {
            allow: Rule::list(rule),
            ..Default::default()
        };
        let (mut shell, _) = launch(&mut boot, &workspace.0, "q-skill", permissions);
        let ask = submit(&mut shell, "Load it.");
        if matches!(rule, "Skill(q-skill)" | "Skill") {
            assert!(!ask);
            let record = result(&records(&workspace.0), "load");
            assert_eq!(record["permissionDecision"]["ruleSource"], "cliArg");
            assert_eq!(record["toolUseResult"]["success"], true);
        } else {
            assert!(ask, "{rule}");
            shell.key(Key::Esc);
            shell.wait(|s| !s.conversation.busy());
        }
    }
}

#[test]
fn ask_overrides_allow_even_without_declared_tools() {
    for rule in ["Skill(p29-skill)", "Skill"] {
        let (workspace, _) = skill_workspace("s2-ask");
        std::fs::write(
            workspace.0.join(".ryuzi/settings.local.json"),
            json!({"permissions":{"ask":[rule],"allow":["Skill(p29-skill)"]}}).to_string(),
        )
        .unwrap();
        let mut boot = Boot::default();
        let (mut shell, _) = launch(&mut boot, &workspace.0, "p29-skill", Default::default());
        assert!(submit(&mut shell, "Load it."));
        assert_eq!(shell.screen()[27], " Use skill \"p29-skill\"?");
        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(
            result(&records(&workspace.0), "load")["permissionDecision"]["grantScope"],
            "once"
        );
    }
}

#[test]
fn named_deny_precedes_ask_and_allow() {
    let (workspace, _) = skill_workspace("s2-deny");
    std::fs::write(
        workspace.0.join(".ryuzi/settings.local.json"),
        json!({"permissions":{"ask":["Skill"],"allow":["Skill"]}}).to_string(),
    )
    .unwrap();
    let mut boot = Boot::default();
    let launch_rules = permission::Launch {
        deny: Rule::list("Skill(p29-skill)"),
        ..Default::default()
    };
    let (mut shell, provider) = launch(&mut boot, &workspace.0, "p29-skill", launch_rules);
    assert!(!submit(&mut shell, "Load it."));
    assert!(provider.requests()[0]
        .tools
        .iter()
        .any(|t| t.name == "Skill"));
    let record = result(&records(&workspace.0), "load");
    assert_eq!(record["message"]["content"][0]["outcome"], "not-run");
    assert!(record.get("permissionDecision").is_none());
    assert!(
        matches!(provider.requests()[1].messages.last(),Some(Message::UserBlocks(b)) if matches!(&b[..],[Content::ToolResult(r)] if r.content == "Skill execution blocked by permission rules"))
    );
}

fn mode_case(mode: Mode) {
    let workspace = workspace(mode.name());
    let mut boot = Boot::default();
    let permissions = permission::Launch {
        mode: Some(mode),
        ..Default::default()
    };
    let (mut shell, provider) = launch(&mut boot, &workspace.0, "q-skill", permissions.clone());
    if mode == Mode::BypassPermissions {
        // Shell startup falls back to default. Check the active mode separately.
        let actions = shell_actions(
            &workspace.0,
            &permissions,
            &[],
            &cli::Reopen::New,
            None,
            shell.skills.as_ref(),
        );
        let mut actions = actions.lock().unwrap();
        actions.set_shell_mode(mode);
        let Content::ToolUse(call) = tool_call("load", "Skill", json!({"skill":"q-skill"})) else {
            unreachable!()
        };
        assert!(matches!(
            actions.check(&call),
            crate::application::tools::Check::Run(permission::Grant::Mode)
        ));
    }
    let asks = submit(&mut shell, "Load it.");
    if mode == Mode::DontAsk {
        assert!(!asks);
        assert!(
            matches!(provider.requests()[1].messages.last(),Some(Message::UserBlocks(b)) if matches!(&b[..],[Content::ToolResult(r)] if r.content.contains("don't ask mode")))
        );
    } else {
        assert!(asks);
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
    }
}

#[test]
fn default_mode() {
    mode_case(Mode::Default);
}
#[test]
fn accept_edits() {
    mode_case(Mode::AcceptEdits);
}
#[test]
fn plan() {
    mode_case(Mode::Plan);
}
#[test]
fn dont_ask() {
    mode_case(Mode::DontAsk);
}
#[test]
fn bypass() {
    mode_case(Mode::BypassPermissions);
}

#[test]
fn bare_deny_removes_skill_and_refuses_the_call() {
    let (workspace, _) = skill_workspace("skill-deny");
    let mut boot = Boot::default();
    let permissions = permission::Launch {
        deny: Rule::list("Skill"),
        ..Default::default()
    };
    let (mut shell, provider) = launch(&mut boot, &workspace.0, "p29-skill", permissions);
    shell.prompt("Load it.");
    let requests = provider.requests();
    assert!(!requests[0].tools.iter().any(|t| t.name == "Skill"));
    assert!(!requests[0]
        .context
        .environment
        .as_ref()
        .unwrap()
        .contains("p29-skill"));
    assert!(
        matches!(requests[1].messages.last(), Some(Message::UserBlocks(blocks))
        if matches!(&blocks[..], [Content::ToolResult(r)] if r.content.contains("No such tool available: Skill")))
    );
}
