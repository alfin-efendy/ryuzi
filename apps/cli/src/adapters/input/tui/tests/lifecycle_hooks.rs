//! Real command hooks around the shell's in-process recording Provider.
use super::*;
use crate::adapters::output::hooks::Commands;
use serde_json::{json, Value};
use std::fs;

pub(super) fn group(command: &str) -> Value {
    json!({"hooks":[{"type":"command","command":command}]})
}

fn inputs(scratch: &Scratch) -> Vec<Value> {
    fs::read_to_string(scratch.0.join("events"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn install(shell: &mut Shell<'_>, scratch: &Scratch, commands: Commands) {
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.clone());
    shell.conversation.hooks = Some(ToolHooks::new(
        commands,
        scratch.0.clone(),
        scratch.0.clone(),
        &shell.session,
    ));
    shell.transcript = shell
        .conversation
        .open_launch(cleared_journal(scratch), &Reopened::default());
}

fn interactive(
    boot: &mut Boot,
    turns: Vec<Vec<Content>>,
    policy: Policy,
) -> (Shell<'_>, ToolRecord) {
    tool_shell_with(
        boot,
        anthropic().turns(turns).shared(),
        policy,
        None,
        read_places(),
        vec![],
        true,
    )
}

pub(super) fn lifecycle<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    hooks: Value,
    turns: Vec<Vec<Content>>,
) -> (Shell<'a>, ToolRecord) {
    let (mut shell, record) = interactive(boot, turns, Policy::default());
    let commands = Commands::shell_from_settings(&json!({"hooks":hooks}));
    install(&mut shell, scratch, commands);
    (shell, record)
}

fn context(request: &Request, note: &str) -> bool {
    request
        .context
        .environment
        .as_ref()
        .is_some_and(|env| env.contains(note))
        || request.messages.contains(&Message::System(note.into()))
}

#[test]
fn session_sources() {
    let scratch = Scratch::new("lifecycle-start");
    let mut boot = Boot::default();
    let groups = ["start.*", "resume", "clear", "compact"].map(|source| {
        let mut hook = group(&format!("cat >> events; echo '{source}'"));
        hook["matcher"] = json!(source);
        hook
    });
    let (mut shell, record) = lifecycle(
        &mut boot,
        &scratch,
        json!({"SessionStart":groups}),
        vec![text("Done."); 4],
    );
    assert_eq!(inputs(&scratch).len(), 1);
    shell.prompt("First");
    shell.prompt("Second");
    let opened = Opened {
        id: "picked".into(),
        recorder: Recorder::new(Box::new(Writer::create(
            scratch.0.join("picked.jsonl"),
            &scratch.0,
            Entrypoint::Shell,
        ))),
        reopened: Reopened {
            id: Some("picked".into()),
            ..Default::default()
        },
    };
    assert!(shell
        .resume_selected(Resume::Picker("/resume".into()), Some(opened), |_, _| {
            panic!("empty history needs no transfer")
        })
        .unwrap());
    assert_eq!(inputs(&scratch).len(), 2);
    shell.prompt("After resume");
    assert!(shell.clear("/clear".into()));
    let events = inputs(&scratch);
    assert_eq!(events.len(), 3);
    shell.prompt("After clear");
    assert_eq!(inputs(&scratch), events);
    let requests = record.provider.requests();
    for (i, (source, session, index, output)) in [
        ("startup", "session", 0, "start.*"),
        ("resume", "picked", 2, "resume"),
        ("clear", shell.session.as_str(), 3, "clear"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(events[i]["source"], source);
        assert_eq!(events[i]["session_id"], session);
        assert_eq!(events[i]["hook_event_name"], "SessionStart");
        assert!(context(
            &requests[index],
            &format!("SessionStart:{source} hook success: {output}")
        ));
    }
}

#[test]
fn prompt_input_and_context() {
    let scratch = Scratch::new("lifecycle-submit");
    let mut boot = Boot::default();
    let command = r#"cat >> events; echo '{"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":"EXTRA"}}'"#;
    let (mut shell, record) = lifecycle(
        &mut boot,
        &scratch,
        json!({"UserPromptSubmit":[group(command)]}),
        vec![text("One"), text("Two")],
    );
    shell.enter("/status");
    shell.key(Key::Esc);
    assert!(inputs(&scratch).is_empty());
    for prompt in ["Hello", "Again"] {
        shell.prompt(prompt);
    }
    let events = inputs(&scratch);
    assert_eq!(events.len(), 2);
    assert_ne!(events[0]["prompt_id"], events[1]["prompt_id"]);
    let requests = record.provider.requests();
    for (i, prompt) in ["Hello", "Again"].into_iter().enumerate() {
        let id = events[i]["prompt_id"].as_str().unwrap();
        assert_eq!(id.len(), 36);
        assert_eq!(
            events[i],
            json!({"session_id":"session","transcript_path":scratch.0.join("new.jsonl"),
                "cwd":scratch.0,"prompt_id":id,"permission_mode":"default",
                "hook_event_name":"UserPromptSubmit","prompt":prompt})
        );
        assert!(context(
            &requests[i],
            "UserPromptSubmit hook additional context: EXTRA"
        ));
    }
}

#[test]
fn blocked_draft() {
    let scratch = Scratch::new("lifecycle-block");
    let mut boot = Boot::default();
    let (mut shell, record) = lifecycle(
        &mut boot,
        &scratch,
        json!({"SessionStart":[group("echo START")],
            "UserPromptSubmit":[group("if ! test -e once; then touch once; echo REFUSED >&2; exit 2; fi")],
            "Stop":[group("cat >> events")]}),
        vec![],
    );
    shell.prompt("Keep this");
    assert!(record.provider.requests().is_empty());
    assert_eq!(shell.composer.draft().text(), "Keep this");
    assert!(inputs(&scratch).is_empty());
    assert!(shell.screen().join("\n").contains("REFUSED"));
    shell.prompt("");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 1);
    assert!(context(
        &requests[0],
        "SessionStart:startup hook success: START"
    ));
    assert_eq!(inputs(&scratch).len(), 1);
}

#[test]
fn stop_continues() {
    let scratch = Scratch::new("lifecycle-stop");
    let mut boot = Boot::default();
    let stop = "cat >> events; if ! test -e once; then touch once; echo AGAIN >&2; exit 2; fi";
    let (mut shell, record) = lifecycle(
        &mut boot,
        &scratch,
        json!({"UserPromptSubmit":[group("cat >> events")],"Stop":[group(stop)]}),
        vec![text("First"), text("Second"), text("Third")],
    );
    shell.prompt("Go");
    let events = inputs(&scratch);
    assert_eq!(events.len(), 3);
    for (i, reply) in [(1, "First"), (2, "Second")] {
        assert_eq!(events[i]["hook_event_name"], "Stop");
        assert_eq!(events[i]["prompt_id"], events[0]["prompt_id"]);
        assert_eq!(events[i]["stop_hook_active"], i == 2);
        assert_eq!(events[i]["last_assistant_message"], reply);
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let reminder = crate::application::hooks::stop_reminder(&[format!("[{stop}]: AGAIN\n")]);
    assert_eq!(requests[1].messages.last(), Some(&reminder));
    assert!(shell.screen().join("\n").contains("AGAIN"));
    shell.prompt("Next");
    assert!(record.provider.requests()[2].messages.contains(&reminder));
}

#[test]
fn no_stop_on_interrupt_or_failure() {
    for interrupt in [false, true] {
        let scratch = Scratch::new("lifecycle-no-stop");
        let mut boot = Boot::default();
        let failure = (!interrupt).then(|| TurnError::Failed("request failed".into()));
        let (provider, release) = anthropic().scripted(vec![], failure);
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            Policy::default(),
            None,
            read_places(),
            vec![],
            true,
        );
        let settings = json!({"hooks":{"Stop":[group("cat >> events")]}});
        install(
            &mut shell,
            &scratch,
            Commands::shell_from_settings(&settings),
        );
        shell.enter("Go");
        shell.wait(|_| !record.provider.requests().is_empty());
        if interrupt {
            shell.key(Key::Esc);
        }
        release.send(()).unwrap();
        shell.wait(|shell| shell.can_resume());
        assert!(inputs(&scratch).is_empty());
    }
}

#[test]
fn queued_prompts() {
    let scratch = Scratch::new("lifecycle-queued");
    let mut boot = Boot::default();
    let turns = vec![vec![bash_call("one", "echo one", "Echo")], text("Done")];
    let (mut shell, record) = interactive(&mut boot, turns, allow_bash());
    let command = r#"read -r line; printf '%s\n' "$line" >> events
case "$line" in *DENY*) echo REFUSED >&2; exit 2;; *ALLOW*) echo EXTRA;; esac"#;
    let settings = json!({"hooks":{"UserPromptSubmit":[group(command)]}});
    install(
        &mut shell,
        &scratch,
        Commands::shell_from_settings(&settings),
    );
    shell.enter("Go");
    shell.enter("ALLOW");
    shell.enter("DENY");
    shell.wait(|s| !s.conversation.busy());
    let events = inputs(&scratch);
    assert_eq!(events.len(), 3);
    assert_eq!(events[1]["prompt"], "ALLOW");
    assert_eq!(events[2]["prompt"], "DENY");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert!(context(
        &requests[1],
        "UserPromptSubmit hook success: EXTRA"
    ));
    assert!(!format!("{:?}", requests[1].messages).contains("DENY"));
    assert_eq!(shell.composer.draft().text(), "DENY");
}

#[test]
fn notification_is_not_a_submission() {
    let scratch = Scratch::new("lifecycle-background");
    let mut boot = Boot::default();
    let turns = vec![background_calls(1), text("Started"), text("Notified")];
    let (mut shell, record) = interactive(&mut boot, turns, allow_bash());
    let log = group("cat >> events");
    let settings = json!({"hooks":{"UserPromptSubmit":[log],"Stop":[log]}});
    install(
        &mut shell,
        &scratch,
        Commands::shell_from_settings(&settings),
    );
    shell.prompt("Start it");
    let events = inputs(&scratch);
    assert_eq!(events.len(), 2);
    assert_eq!(events[1]["last_assistant_message"], "Started");
    assert_eq!(events[1]["background_tasks"][0]["id"], TASK);
    record.end_task(TASK, 0);
    shell.wait(|s| s.conversation.can_resume());
    assert_eq!(record.provider.requests().len(), 3);
    assert_eq!(inputs(&scratch), events);
}

#[test]
fn project_gates() {
    for (trusted, disabled, count) in [(true, true, 0), (false, false, 0), (true, false, 3)] {
        let scratch = Scratch::new("lifecycle-gates");
        let mut boot = Boot::default();
        let log = group("cat >> events");
        let settings = json!({"disableAllHooks":disabled,"hooks":{
            "SessionStart":[log],"UserPromptSubmit":[log],"Stop":[log]}});
        fs::create_dir_all(scratch.0.join(".ryuzi")).unwrap();
        fs::write(scratch.0.join(settings::PROJECT_FILE), settings.to_string()).unwrap();
        let commands = Commands::for_shell(&scratch.0, trusted, &Default::default());
        let (mut shell, _) = interactive(&mut boot, vec![text("Done")], Policy::default());
        install(&mut shell, &scratch, commands);
        shell.prompt("Go");
        assert_eq!(inputs(&scratch).len(), count);
    }
}
