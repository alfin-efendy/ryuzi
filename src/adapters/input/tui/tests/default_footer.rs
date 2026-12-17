use super::*;
use permission::{Launch, SourceSettings};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs;

fn idle() -> String {
    let mut boot = Boot::default();
    let shell = shell(&mut boot, talk(chat(&[])).0);
    shell.screen()[39].clone()
}

#[test]
fn after_the_cycle() {
    let cycle: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/mode-cycle-no-auto-120x40.json"
    ))
    .unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    for step in [1, 2, 7] {
        shell.key(Key::BackTab);
        let row = cycle["steps"][step]["rows"]["39"].as_str().unwrap();
        assert_eq!(shell.screen()[39], row.trim_end_matches("{agentsSuffix}"));
    }
}

#[test]
fn user_default() {
    let settings: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/settings/permission-default-mode-and-bypass-120x40.json"
    ))
    .unwrap();
    let row = settings["screens"]["userDefault"]["rows"]["39"]
        .as_str()
        .unwrap();
    assert_eq!(row.trim_end_matches("{agentsSuffix}"), idle());
}

#[test]
fn local_model() {
    let model: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/terminal/model-origin-display.json"
    ))
    .unwrap();
    let row = model["cases"][0]["composer"]["rows"]["39"]
        .as_str()
        .unwrap();
    assert_eq!(row.trim_end_matches(" · ← for agents"), idle());
}

fn turn_keys() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/turn-keys-120x40.json"
    ))
    .unwrap()
}

#[test]
fn with_text() {
    let ask: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/settings/webfetch-read-ask-prompt-120x40.json"
    ))
    .unwrap();
    // k-early-1 after cancellation records the literal row described by composerFooter.
    let keys = turn_keys();
    let row = keys["cases"][6]["steps"][1]["rows"]["39"].as_str().unwrap();
    assert!(ask["expected"]["composerFooter"]
        .as_str()
        .unwrap()
        .contains(&format!("'{row}' while the draft holds text")));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.key(Key::Char('1'));
    assert_eq!(shell.screen()[39], row);
}

#[test]
fn typed_resume_id_stays_in_the_draft() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell
        .composer
        .post_effort(Some("◐ medium · /effort".into()));
    let line = "/resume 3b9c2f4e-5619-4000-8000-123456789abc";
    // Only bare /resume dispatches the picker. With an ID the draft stays put.
    assert!(shell.enter(line).is_empty());
    assert_eq!(shell.composer.draft().text(), line);
    let keys = turn_keys();
    let draft = &keys["cases"][6]["held"]["39"];
    assert_eq!(draft, &shell.screen()[39]);
    assert!(shell.screen()[35].ends_with("◐ medium · /effort"));
    shell
        .composer
        .expire(Instant::now() + Duration::from_secs(10));
    assert_eq!(shell.screen()[35], "");
    assert_eq!(draft, &shell.screen()[39]);
}

#[test]
fn during_turn() {
    let keys = turn_keys();
    let (provider, _release) = anthropic().gated(&["Done."]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[provider.shared()])).0);
    shell.login_recording("anthropic");
    shell.enter("Do it.");
    assert!(shell.conversation.turn_running());
    let empty = keys["cases"][7]["held"]["39"].as_str().unwrap();
    assert_eq!(
        shell.screen()[39],
        empty.trim_end_matches(" · ← for agents")
    );
    shell.key(Key::Char('1'));
    assert_eq!(keys["cases"][6]["held"]["39"], shell.screen()[39]);
}

#[test]
fn narrow() {
    let wrap: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/prompt-choice-wrap-120x40-80x24.json"
    ))
    .unwrap();
    let row = &wrap["cases"][9]["rows"]["after Esc"]["23"];
    let mut boot = Boot::default();
    let shell = shell(&mut boot, talk(chat(&[])).0);
    assert_eq!(row, &shell.screen_at(80, 24)[23]);
    // Not measured at 60x20 or below. Use the usual footer clipping.
    assert_eq!(row, &shell.screen_at(60, 20)[19]);
    assert_eq!(shell.screen_at(17, 20)[19], "  ⏸ manual mode o");
    let (_, frame) = shell.frame(None, 17, 20);
    assert_eq!(
        view::classic_frame(17, 20, &frame).last().unwrap(),
        "  ⏸ manual mode o"
    );
}

// The consent and bypass cases from permission-default-mode-and-bypass-120x40.json.
const SKIP: [&str; 2] = ["--dangerously-skip-permissions", "--yolo"];
const ALLOW: &str = "--allow-dangerously-skip-permissions";
const FOOTER: &str = "  ⏵⏵ bypass permissions on (shift+tab to cycle)";

fn launch(args: &[&str]) -> Launch {
    let args: Vec<_> = args.iter().map(OsString::from).collect();
    let Ok(cli::Invocation::Interactive { permissions, .. }) = cli::parse(&args) else {
        panic!("{args:?}");
    };
    permissions
}

fn policy(launch: &Launch, sources: &[(Source, &SourceSettings)]) -> Policy {
    shell_policy(launch, sources, None, ModeOpening::Picker)
}

fn answer(keys: &[Key]) -> super::super::Answer {
    let dialog = Dialog::Bypass;
    let mut focus = dialog.first_focus();
    let mut armed = None;
    for &key in keys {
        if let Some(answer) = dialog_key(&dialog, key, &mut focus, &mut armed) {
            return answer;
        }
    }
    panic!("no answer")
}

#[test]
fn warning_and_exit_keys() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/settings/permission-default-mode-and-bypass-120x40.json"
    ))
    .unwrap();
    let dialog = Dialog::Bypass;
    assert_eq!(dialog.first_focus(), 0);
    for (index, screen) in ["consentDialog", "consentAcceptFocused"].iter().enumerate() {
        let rows = dialog.rows(WIDTH, index, false);
        assert_eq!(rows.len(), 17);
        for (i, row) in rows.iter().enumerate() {
            let expected = &fixture["screens"][*screen]["rows"][i.to_string()];
            if index == 0 || !expected.is_null() {
                assert_eq!(
                    row,
                    &expected
                        .as_str()
                        .unwrap_or("")
                        .replace("Claude Code", "Ryuzi")
                        .replace("{boxRule}", &"─".repeat(WIDTH))
                );
            }
        }
    }
    for flag in SKIP.into_iter().chain([ALLOW]) {
        let scratch = Scratch::new("bypass-declined");
        let file = scratch.0.join("settings.json");
        for (keys, status) in [
            (&[Key::Enter][..], 1),
            (&[Key::Down, Key::Esc], 0),
            (&[Key::Char('1'), Key::Char('2'), Key::Esc], 0),
            (&[Key::CtrlC, Key::CtrlC], 1),
        ] {
            let mut options = launch(&[flag]);
            let result = confirm_bypass(&mut options, &[], Some(&file), || Ok(answer(keys)));
            let ending = result.unwrap().unwrap_err();
            assert_eq!(ending.code, status);
            assert!(!file.exists());
            assert_eq!(policy(&options, &[]).mode, Mode::Default);
            assert!(!policy(&options, &[]).bypass_available);
        }
    }
}

#[test]
fn consent_is_user_only_and_once() {
    let user = SourceSettings {
        default_mode: Some(Some(Mode::BypassPermissions)),
        ..Default::default()
    };
    for args in [
        &[SKIP[0]][..],
        &[SKIP[1]],
        &["--permission-mode", "bypassPermissions"],
        &[],
        &[ALLOW],
    ] {
        let scratch = Scratch::new("bypass-consent");
        let file = scratch.0.join("settings.json");
        let mut expected = json!({"theme":"auto", "custom":[1,2]});
        fs::write(&file, expected.to_string()).unwrap();
        let sources = [(Source::User, &user)];
        let sources = if args.is_empty() { &sources[..] } else { &[] };
        for first in [true, false] {
            let mut options = launch(args);
            let result = confirm_bypass(&mut options, sources, Some(&file), || {
                assert!(first);
                Ok(answer(&[Key::Down, Key::Enter]))
            });
            assert!(matches!(result, Ok(Ok(false))));
            let start = policy(&options, sources);
            assert!(start.bypass_available);
            let mode = if args == [ALLOW] {
                Mode::Default
            } else {
                Mode::BypassPermissions
            };
            assert_eq!(start.mode, mode);
            expected["skipDangerousModePermissionPrompt"] = true.into();
            let saved = fs::read_to_string(&file).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&saved).unwrap(), expected);
            if first {
                fs::write(&file, expected.to_string()).unwrap();
            } else {
                assert_eq!(saved, expected.to_string());
            }
        }
        for source in [Source::Local, Source::Project] {
            let mut options = Launch::default();
            let sources = [(source, &user)];
            assert!(matches!(
                confirm_bypass(&mut options, &sources, Some(&file), || panic!()),
                Ok(Ok(false))
            ));
            let start = policy(&options, &sources);
            assert_eq!(start.mode, Mode::Default);
            assert!(!start.bypass_available);
        }
    }
}

#[test]
fn disable_drops_bypass_even_after_allow_consent() {
    let disabled = SourceSettings {
        disable_bypass: true,
        ..Default::default()
    };
    for source in [Source::User, Source::Project, Source::Local] {
        let sources = [(source, &disabled)];
        for flag in SKIP.into_iter().chain([ALLOW]) {
            let scratch = Scratch::new("bypass-disabled");
            let file = scratch.0.join("settings.json");
            let mut options = launch(&[flag]);
            let result = confirm_bypass(&mut options, &sources, Some(&file), || {
                assert_eq!(flag, ALLOW);
                Ok(answer(&[Key::Down, Key::Enter]))
            });
            let Ok(Ok(blocked)) = result else {
                panic!("{flag}");
            };
            assert_eq!(blocked, flag != ALLOW);
            assert_eq!(settings::bypass_consent(&file), flag == ALLOW);
            let start = policy(&options, &sources);
            assert_eq!(start.mode, Mode::Default);
            assert!(!start.bypass_available);
            let mut boot = Boot::default();
            let (mut shell, _) = tool_shell(&mut boot, vec![], start, None);
            if flag != ALLOW {
                shell.composer.bypass_disabled();
                let notice = "Bypass permissions mode was disabled by settings";
                assert_eq!(shell.screen()[35], format!("{notice:>118}"));
                let later = Instant::now() + Duration::from_secs(9);
                shell.composer.expire(later);
                assert!(!shell.screen()[35].contains("disabled"));
            }
            for footer in [ACCEPT_EDITS_FOOTER, PLAN_FOOTER, DEFAULT_FOOTER] {
                shell.key(Key::BackTab);
                assert_eq!(shell.screen()[39], footer);
            }
        }
    }
}

#[test]
fn explicit_disables_and_resume() {
    let scratch = Scratch::new("bypass-explicit");
    let file = scratch.0.join("settings.json");
    let disable = r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#;
    fs::write(&file, disable).unwrap();
    for flag in SKIP {
        for (option, value) in [
            ("--settings", disable),
            ("--settings", file.to_str().unwrap()),
            ("--managed-settings", disable),
        ] {
            let mut options = launch(&[option, value, flag]);
            assert!(matches!(
                confirm_bypass(&mut options, &[], None, || panic!()),
                Ok(Ok(true))
            ));
            assert_eq!(policy(&options, &[]).mode, Mode::Default);
        }
        let id = "11111111-1111-4111-8111-111111111111";
        let saved = Some(SavedMode::PromptOrKey(Mode::BypassPermissions));
        for reopen in [cli::Reopen::Resume(id.into()), cli::Reopen::Continue] {
            let opening = ModeOpening::Launch(Opener::Shell, &reopen);
            let start = shell_policy(&Launch::default(), &[], saved, opening);
            assert_eq!(start.mode, Mode::Default);
            let mut options = launch(&[flag]);
            options.bypass_confirmed = true;
            let start = shell_policy(&options, &[], saved, opening);
            assert_eq!(start.mode, Mode::BypassPermissions);
            let args = [OsString::from(flag)];
            assert_eq!(cli::resume_flags(&args), flag);
        }
    }
}

#[test]
fn plan_approval_with_bypass() {
    for key in [Key::Enter, Key::BackTab, Key::Char('1')] {
        let mut options = launch(&[ALLOW, "--permission-mode", "plan"]);
        options.bypass_confirmed = true;
        let mut boot = Boot::default();
        let mut shell = planning_with(&mut boot, PLAN, policy(&options, &[]));
        shell.enter("Plan the marker.");
        shell.wait(|s| s.conversation.modal());
        assert!(shell.screen()[34].contains("switch to BYPASS PERMISSIONS"));
        shell.key(key);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(shell.screen()[39], FOOTER);
    }
}

#[test]
fn tools_cycle_and_journal() {
    for flag in SKIP.into_iter().chain([ALLOW]) {
        let scratch = Scratch::new("bypass-tools");
        let path = scratch.0.join("session.jsonl");
        let mut options = launch(&[flag]);
        options.bypass_confirmed = true;
        let rules = SourceSettings {
            deny: vec![Rule::parse("Bash(mkdir denied)").unwrap()],
            ask: vec![Rule::parse("Bash(mkdir ask)").unwrap()],
            ..Default::default()
        };
        let start = policy(&options, &[(Source::User, &rules)]);
        let mut boot = Boot::default();
        let file = r"D:\p\ws\note.txt";
        let turns = vec![
            vec![bash_call("bash", "mkdir marker", "Create marker")],
            vec![write_call("write", file, "hello")],
            vec![bash_call("deny", "mkdir denied", "Denied")],
            text("Done."),
            vec![bash_call("ask", "mkdir ask", "Ask")],
            text("Done."),
        ];
        let (mut shell, record) = journal_shell(&mut boot, turns, start, None, &path);
        if flag == ALLOW {
            assert_eq!(shell.screen()[39], DEFAULT_FOOTER);
            for _ in 0..3 {
                shell.key(Key::BackTab);
            }
        }
        assert_eq!(shell.screen()[39], FOOTER);
        shell.prompt("Create the marker and note.");
        assert!(shell.conversation.panel(WIDTH).is_none());
        assert_eq!(record.ran(), ["mkdir marker"]);
        assert_eq!(record.file(file).as_deref(), Some("hello"));
        assert_eq!(record.provider.requests().len(), 4);
        for footer in [DEFAULT_FOOTER, ACCEPT_EDITS_FOOTER, PLAN_FOOTER, FOOTER] {
            shell.key(Key::BackTab);
            assert_eq!(shell.screen()[39], footer);
        }
        shell.enter("Ask.");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some() || !s.conversation.busy());
        assert!(shell.conversation.panel(WIDTH).is_some());
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
        drop(shell);
        assert!(kept(&path).iter().any(|r| matches!(
            r,
            Record::PermissionMode {
                mode: Mode::BypassPermissions,
                ..
            }
        )));
    }
}
