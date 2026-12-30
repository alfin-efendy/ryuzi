use super::super::dialogs::hinted;
use super::*;
use permission::{Launch, SourceSettings};
use serde_json::{json, Value};
use settings::BypassConsent;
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
        "../../../../../../../tests/fixtures/authorization/mode-cycle-no-auto-120x40.json"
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
        "../../../../../../../tests/fixtures/settings/permission-default-mode-and-bypass-120x40.json"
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
        "../../../../../../../tests/fixtures/terminal/model-origin-display.json"
    ))
    .unwrap();
    let row = model["cases"][0]["composer"]["rows"]["39"]
        .as_str()
        .unwrap();
    assert_eq!(row.trim_end_matches(" · ← for agents"), idle());
}

fn turn_keys() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/turn-keys-120x40.json"
    ))
    .unwrap()
}

#[test]
fn with_text() {
    let ask: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/settings/webfetch-read-ask-prompt-120x40.json"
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
        "../../../../../../../tests/fixtures/authorization/prompt-choice-wrap-120x40-80x24.json"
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
    let mut console = super::super::terminal::scripted("");
    for &key in keys {
        if let Some(answer) = dialog_key(&dialog, key, &mut focus, &mut console) {
            return answer;
        }
    }
    panic!("no answer")
}

#[test]
fn warning_and_exit_keys() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/settings/permission-default-mode-and-bypass-120x40.json"
    ))
    .unwrap();
    let dialog = Dialog::Bypass;
    assert_eq!(dialog.first_focus(), 0);
    let mut console = super::super::terminal::scripted("");
    let mut focus = dialog.first_focus();
    assert!(dialog_key(&dialog, Key::CtrlC, &mut focus, &mut console).is_none());
    assert_eq!(
        dialog.rows(WIDTH, focus, hinted(&console).is_some())[16],
        "  Press Ctrl-C again to exit"
    );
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
            let result = confirm_bypass(&mut options, &[], BypassConsent::File(&file), || {
                Ok(answer(keys))
            });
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
            let result = confirm_bypass(&mut options, sources, BypassConsent::File(&file), || {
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
                confirm_bypass(
                    &mut options,
                    &sources,
                    BypassConsent::File(&file),
                    || panic!()
                ),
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
            let result = confirm_bypass(&mut options, &sources, BypassConsent::File(&file), || {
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

/// `--proactivity` starts in its own mode, and the shell still says that the settings turned off
/// the bypass they ask for (chunk-7n4mfxe1.js `Kbo`, which keeps the notice; not recorded).
#[test]
fn a_level_keeps_the_notice_of_a_disabled_bypass() {
    for level in ["ask", "proactive"] {
        for disable_bypass in [true, false] {
            let mut options = launch(&["--proactivity", level]);
            let settings = SourceSettings {
                default_mode: Some(Some(Mode::BypassPermissions)),
                disable_bypass,
                ..Default::default()
            };
            let sources = [(Source::User, &settings)];
            let result = confirm_bypass(&mut options, &sources, BypassConsent::Missing, || {
                panic!("a level needs no consent")
            });
            assert!(matches!(result, Ok(Ok(blocked)) if blocked == disable_bypass));
            assert!(!options.bypass_confirmed);
        }
    }
}

#[test]
fn explicit_settings_must_only_disable_bypass() {
    let scratch = Scratch::new("bypass-extra");
    let file = scratch.0.join("settings.json");
    let unsupported = |args: &[&str]| {
        let args: Vec<_> = args.iter().map(OsString::from).collect();
        assert!(
            matches!(cli::parse(&args), Ok(cli::Invocation::Unsupported)),
            "{args:?}"
        );
    };
    for extra in [
        r#"{"permissions":{"disableBypassPermissionsMode":"disable","deny":["Write"]}}"#,
        r#"{"permissions":{"disableBypassPermissionsMode":"disable"},"model":"m"}"#,
        r#"{"permissions":{"ask":["Write"]},"permissions":{"disableBypassPermissionsMode":"disable"}}"#,
    ] {
        fs::write(&file, extra).unwrap();
        for option in ["--settings", "--managed-settings"] {
            for value in [extra, file.to_str().unwrap()] {
                unsupported(&[option, value, SKIP[0]]);
            }
        }
    }
    let disable = r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#;
    unsupported(&["--settings", disable, "-p", "prompt"]);
    unsupported(&["-p", "prompt", ALLOW]);
}

#[test]
fn explicit_disable_requires_one_exact_json_value() {
    let scratch = Scratch::new("bypass-json");
    let file = scratch.0.join("{settings.json");
    let exact = r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#;
    let bom = format!("\u{feff}{exact}");
    let duplicate = r#"{"permissions":{"disableBypassPermissionsMode":"disable","disableBypassPermissionsMode":"disable"}}"#;
    let escaped = r#"{"permissions":{"disableBypassPermissionsMode":"\u0064isable"}}"#;
    let trailing = format!("{exact} extra");
    for (text, accepted) in [
        (bom.as_str(), false),
        (duplicate, false),
        (escaped, true),
        (trailing.as_str(), false),
        (exact, true),
    ] {
        assert_eq!(settings::explicit_bypass_disable(text), accepted, "{text}");
        // A full path can name a file starting with '{'. A bare '{' starts inline JSON.
        fs::write(&file, text).unwrap();
        assert_eq!(
            settings::explicit_bypass_disable(file.to_str().unwrap()),
            accepted,
            "{text}"
        );
    }
    assert!(!settings::explicit_bypass_disable("{settings.json"));
}

#[test]
fn skip_precedes_plan_and_stays_in_the_cycle() {
    for flag in SKIP {
        let mut options = launch(&[flag, "--permission-mode", "plan"]);
        let scratch = Scratch::new("skip-plan");
        let file = scratch.0.join("settings.json");
        assert!(matches!(
            confirm_bypass(&mut options, &[], BypassConsent::File(&file), || Ok(
                super::super::Answer::Proceed
            )),
            Ok(Ok(false))
        ));
        let mut boot = Boot::default();
        let (mut shell, _) = tool_shell(&mut boot, vec![], policy(&options, &[]), None);
        assert_eq!(shell.screen()[39], FOOTER);
        for footer in [DEFAULT_FOOTER, ACCEPT_EDITS_FOOTER, PLAN_FOOTER, FOOTER] {
            shell.key(Key::BackTab);
            assert_eq!(shell.screen()[39], footer);
            assert!(!shell
                .screen()
                .join("\n")
                .contains("Session was started with bypass"));
        }
    }
}

#[test]
fn explicit_disables_and_resume() {
    let scratch = Scratch::new("bypass-explicit");
    let file = scratch.0.join("settings.json");
    let disable = r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#;
    fs::write(&file, disable).unwrap();
    let saved_file = scratch.0.join("user.json");
    settings::record_bypass_consent(&saved_file).unwrap();
    for flag in SKIP {
        for (option, value) in [
            ("--settings", disable),
            ("--settings", file.to_str().unwrap()),
            ("--managed-settings", disable),
            ("--managed-settings", file.to_str().unwrap()),
        ] {
            let mut options = launch(&[option, value, flag]);
            assert!(matches!(
                confirm_bypass(
                    &mut options,
                    &[],
                    BypassConsent::File(&saved_file),
                    || panic!()
                ),
                Ok(Ok(true))
            ));
            let start = policy(&options, &[]);
            assert_eq!(start.mode, Mode::Default);
            assert!(!start.bypass_available);
            let mut allowed = launch(&[option, value, ALLOW]);
            let saved = BypassConsent::File(&saved_file);
            assert!(matches!(
                confirm_bypass(&mut allowed, &[], saved, || panic!()),
                Ok(Ok(false))
            ));
            assert!(allowed.bypass_confirmed);
            assert!(!policy(&allowed, &[]).bypass_available);
        }
        let id = "11111111-1111-4111-8111-111111111111";
        let saved = Some(SavedMode::PromptOrKey(Mode::BypassPermissions));
        for reopen in [cli::Reopen::Resume(id.into()), cli::Reopen::Continue] {
            let opening = ModeOpening::Launch(Entrypoint::Shell, &reopen);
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
fn invalid_or_unwritable_consent_stops_launch() {
    let scratch = Scratch::new("consent-failure");
    let file = scratch.0.join("settings.json");
    let failure = |consent| {
        let mut options = launch(&[SKIP[0]]);
        let Err(error) = confirm_bypass(&mut options, &[], consent, || {
            Ok(super::super::Answer::Proceed)
        }) else {
            panic!("expected a launch error")
        };
        assert!(!options.bypass_confirmed);
        assert_eq!(policy(&options, &[]).mode, Mode::Default);
        error
    };
    assert_eq!(
        failure(BypassConsent::Missing).to_string(),
        "No user settings folder."
    );
    assert!(!file.exists());
    for input in ["{", "[]", r#"{"theme":"auto"}"#] {
        fs::write(&file, input).unwrap();
        // Atomic replacement needs write access to the parent directory on Unix.
        let target = if cfg!(unix) { &scratch.0 } else { &file };
        let original = target.metadata().unwrap().permissions();
        let readonly = input.starts_with("{\"");
        if readonly {
            let mut locked = original.clone();
            locked.set_readonly(true);
            fs::set_permissions(target, locked).unwrap();
        }
        let error = failure(BypassConsent::File(&file));
        if readonly {
            fs::set_permissions(target, original).unwrap();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        } else {
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), input);
        assert!(!settings::bypass_consent(&file));
    }
}

#[test]
fn fresh_external_profile_saves_consent_once() {
    let scratch = Scratch::new("fresh-consent");
    let workspace = scratch.0.join("workspace");
    fs::create_dir(&workspace).unwrap();
    let file = scratch.0.join("home/.ryuzi/settings.json");
    assert!(!file.parent().unwrap().exists());
    for first in [true, false] {
        let (_, consent) = settings::tool_settings(&workspace, Some(&file));
        assert!(matches!(consent, BypassConsent::File(path) if path == file));
        let mut options = launch(&[SKIP[0]]);
        let result = confirm_bypass(&mut options, &[], consent, || {
            assert!(first, "the second launch should use saved consent");
            Ok(answer(&[Key::Down, Key::Enter]))
        });
        assert!(matches!(result, Ok(Ok(false))));
        assert!(options.bypass_confirmed);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap(),
            json!({"skipDangerousModePermissionPrompt": true})
        );
    }
}

#[test]
fn home_as_workspace_never_saves_consent() {
    let home = Scratch::new("home-consent");
    let profile = home.0.join(".ryuzi");
    let file = profile.join("settings.json");
    for existing in [false, true] {
        if existing {
            fs::create_dir(&profile).unwrap();
        }
        let (_, consent) = settings::tool_settings(&home.0, Some(&file));
        assert!(matches!(consent, BypassConsent::SessionOnly));
    }
}

fn link_folder(target: &Path, link: &Path) -> bool {
    #[cfg(windows)]
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|output| output.status.success());
    #[cfg(not(windows))]
    let made = std::os::unix::fs::symlink(target, link).is_ok();
    if !made {
        eprintln!("Skipping consent check: could not link {link:?} to {target:?}");
    }
    made
}

#[test]
fn linked_workspace_rejects_consent_from_either_repository() {
    let scratch = Scratch::new("linked-workspace-consent");
    let real = scratch.0.join("real");
    let launch_dir = scratch.0.join("launch");
    let workspace = real.join("child");
    let link = launch_dir.join("link");
    for root in [&real, &launch_dir] {
        fs::create_dir_all(root.join(".git")).unwrap();
    }
    fs::create_dir(&workspace).unwrap();
    if !link_folder(&workspace, &link) {
        return;
    }
    for root in [&launch_dir, &real] {
        let file = root.join("profile/settings.json");
        fs::create_dir(file.parent().unwrap()).unwrap();
        let input = r#"{"skipDangerousModePermissionPrompt":true,"permissions":{"defaultMode":"bypassPermissions"}}"#;
        fs::write(&file, input).unwrap();
        let (settings, consent) = settings::tool_settings(&link, Some(&file));
        assert!(matches!(consent, BypassConsent::SessionOnly), "{file:?}");
        let (source, user) = &settings.sources[0];
        assert_eq!(*source, Source::User);
        assert_eq!(user.default_mode, None);
        let mut options = launch(&[SKIP[0]]);
        let result = confirm_bypass(&mut options, &[(*source, user)], consent, || {
            Ok(answer(&[Key::Esc]))
        });
        assert!(matches!(result, Ok(Err(ending)) if ending.code == 0));
        assert!(!options.bypass_confirmed);
    }
}

#[test]
fn profile_link_into_workspace_is_session_only() {
    let scratch = Scratch::new("linked-profile-consent");
    let workspace = scratch.0.join("workspace");
    let profile = scratch.0.join("profile");
    fs::create_dir(&workspace).unwrap();
    if !link_folder(&workspace, &profile) {
        return;
    }
    for file in [
        profile.join("settings.json"),
        profile.join("new/settings.json"),
    ] {
        let (_, consent) = settings::tool_settings(&workspace, Some(&file));
        assert!(matches!(consent, BypassConsent::SessionOnly));
    }
}

#[test]
fn repository_profile_cannot_grant_bypass() {
    let scratch = Scratch::new("repo-consent");
    let ws = scratch.0.join("child");
    fs::create_dir(&ws).unwrap();
    fs::create_dir(scratch.0.join(".git")).unwrap();
    let file = scratch.0.join("settings.json");
    let input = r#"{"permissions":{"defaultMode":"bypassPermissions","deny":["Write"]}}"#;
    fs::write(&file, input).unwrap();
    for folder in [&ws, &ws.join("missing")] {
        let (settings, consent) = settings::tool_settings(folder, Some(&file));
        assert!(matches!(consent, BypassConsent::SessionOnly));
        let (source, user) = &settings.sources[0];
        assert_eq!(*source, Source::User);
        assert_eq!(user.deny.len(), 1);
        assert_eq!(user.default_mode, None);
        let mut options = launch(&[SKIP[1]]);
        assert!(matches!(
            confirm_bypass(&mut options, &[], consent, || Ok(
                super::super::Answer::Proceed
            )),
            Ok(Ok(false))
        ));
        assert!(options.bypass_confirmed);
        assert_eq!(fs::read_to_string(&file).unwrap(), input);
    }
}

#[test]
fn picker_rereads_the_disable_and_drops_bypass() {
    let scratch = Scratch::new("disable-reread");
    let file = settings::source_file(&scratch.0, Source::Project).unwrap();
    fs::create_dir(file.parent().unwrap()).unwrap();
    let mut options = launch(&[SKIP[0]]);
    options.bypass_confirmed = true;
    let reread = || {
        let (settings, _) = settings::tool_settings(&scratch.0, None);
        let sources: Vec<_> = settings.sources.iter().map(|(s, r)| (*s, r)).collect();
        (policy(&options, &sources), settings.web_search)
    };
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![], reread().0, None);
    assert_eq!(shell.screen()[39], FOOTER);
    fs::write(
        &file,
        r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#,
    )
    .unwrap();
    let (policy, service) = reread();
    shell
        .conversation
        .resume_session(policy, read_places(), service);
    assert_eq!(shell.screen()[39], DEFAULT_FOOTER);
    for footer in [ACCEPT_EDITS_FOOTER, PLAN_FOOTER, DEFAULT_FOOTER] {
        shell.key(Key::BackTab);
        assert_eq!(shell.screen()[39], footer);
    }
}

#[test]
fn narrow_and_empty_plan_approval_with_bypass() {
    for plan in [PLAN, ""] {
        let mut options = launch(&[ALLOW, "--permission-mode", "plan"]);
        options.bypass_confirmed = true;
        let mut boot = Boot::default();
        let mut shell = planning_with(&mut boot, plan, policy(&options, &[]));
        shell.enter("Plan the marker.");
        shell.wait(|s| s.conversation.modal());
        shell.screen_at(40, 20);
        shell.key_at(Key::Enter, 40, 20);
        assert_eq!(shell.conversation.mode(), Mode::Plan);
        let rows = shell.screen().join("\n");
        assert_eq!(
            rows.contains("switch to BYPASS PERMISSIONS"),
            !plan.is_empty()
        );
        shell.conversation.typing_paused();
        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(
            shell.screen()[39],
            if plan.is_empty() {
                DEFAULT_FOOTER
            } else {
                FOOTER
            }
        );
    }
}

#[test]
fn plan_approval_with_bypass() {
    for (keys, footer) in [
        (&[Key::Enter][..], FOOTER),
        (&[Key::Char('1'), Key::Enter], FOOTER),
        (&[Key::BackTab], ACCEPT_EDITS_FOOTER),
        (&[Key::Down, Key::BackTab], ACCEPT_EDITS_FOOTER),
        (&[Key::Down, Key::Down, Key::BackTab], ACCEPT_EDITS_FOOTER),
    ] {
        let mut options = launch(&[ALLOW, "--permission-mode", "plan"]);
        options.bypass_confirmed = true;
        let mut boot = Boot::default();
        let mut shell = planning_with(&mut boot, PLAN, policy(&options, &[]));
        shell.enter("Plan the marker.");
        shell.wait(|s| s.conversation.modal());
        assert_eq!(
            shell.screen()[34],
            "   ❯ 1. Yes, and switch to BYPASS PERMISSIONS (no further prompts) for this session"
        );
        for &key in keys {
            shell.key(key);
            if key == Key::Char('1') {
                assert_eq!(shell.conversation.mode(), Mode::Plan);
            }
        }
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(shell.screen()[39], footer);
    }
}

#[test]
fn tools_cycle_and_journal() {
    use crate::adapters::output::journal::{path, Projects};
    use crate::application::session::Store;

    for flag in SKIP.into_iter().chain([ALLOW]) {
        let scratch = Scratch::new("bypass-tools");
        let store = Projects {
            workspace: PathBuf::from(fixture_path!("ws")),
            data: scratch.0.clone(),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        let id = "11111111-1111-4111-8111-111111111111";
        let path = path(&store.data, &store.workspace, id);
        let mut options = launch(&[flag]);
        options.bypass_confirmed = true;
        let rules = SourceSettings {
            deny: vec![Rule::parse("Bash(mkdir denied)").unwrap()],
            ask: vec![Rule::parse("Bash(mkdir ask)").unwrap()],
            ..Default::default()
        };
        let start = policy(&options, &[(Source::User, &rules)]);
        let mut boot = Boot::default();
        let file = fixture_path!("ws", "note.txt");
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
        let records = kept(&path);
        assert!(records.iter().any(|r| matches!(
            r,
            Record::PermissionMode {
                mode: Mode::BypassPermissions,
                ..
            }
        )));
        let reopen = cli::Reopen::Continue;
        for (opening, saved) in [
            (ModeOpening::Picker, store.list().pop().unwrap()),
            (
                ModeOpening::Launch(Entrypoint::Shell, &reopen),
                store.latest(true).unwrap(),
            ),
        ] {
            let mode = store.read(&saved).saved_mode;
            assert_eq!(mode, Some(SavedMode::PromptOrKey(Mode::BypassPermissions)));
            let start = shell_policy(&Launch::default(), &[], mode, opening);
            assert!(!start.bypass_available);
            let (reopened, _) = journal_shell(&mut boot, vec![], start, None, &path);
            assert_eq!(reopened.screen()[39], DEFAULT_FOOTER);
        }
    }
}

/// A resumed Session's badges come back from its whole history (`Zve` and `snt` in
/// chunk-7efwbsvy.js), newest first.
#[test]
fn a_resumed_session_shows_its_badges() {
    use crate::adapters::output::journal::Projects;
    use crate::application::session::Store;
    let scratch = Scratch::new("footer-resumed");
    let store = Projects {
        workspace: PathBuf::from(fixture_path!("ws")),
        data: scratch.0.clone(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    };
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.conversation.footer = super::super::footer::Footer::from(
        "",
        &[
            json!({"type":"regex","pattern":r"https://example\.test/issue/(?<n>\d+)",
            "url":"https://example.test/issue/{n}","label":"Issue {n}"}),
        ],
    );
    let reopened = Reopened {
        history: vec![
            user("Go 1"),
            Message::Assistant("https://example.test/issue/1".into()),
            user("Go 2"),
            Message::Assistant("https://example.test/issue/2".into()),
            user("Go 3"),
            Message::Assistant("Nothing to link.".into()),
        ],
        ..Reopened::default()
    };
    let id = "55555555-5555-4555-8555-555555555555";
    shell
        .conversation
        .open_journal(Recorder::new(store.create(id)), &reopened);
    assert_eq!(
        shell.screen()[39].trim_end(),
        "  ⏸ manual mode on · Issue 2 · Issue 1"
    );
}
