use super::*;
use serde_json::{json, Value};

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/terminal/keybindings-file-120x40.json"
    ))
    .unwrap()
}

fn load(name: &str) -> Loaded {
    parse(
        recording()["expected"][name]["initialFile"]
            .as_str()
            .unwrap(),
        Platform::Windows,
    )
}

#[test]
fn template_matches_the_recorded_blocks() {
    let mut expected = recording()["template"].take();
    let blocks = expected["bindings"].as_array_mut().unwrap();
    // R68 and R69 are deferred. Neither action belongs to Ryuzi's default table.
    blocks[0]["bindings"]
        .as_object_mut()
        .unwrap()
        .remove("ctrl+]");
    blocks[2]["bindings"]
        .as_object_mut()
        .unwrap()
        .remove("space");
    let expected = json!({"bindings":blocks});
    assert_eq!(
        template(Platform::Windows),
        serde_json::to_string_pretty(&expected).unwrap() + "\n"
    );
}

fn action(file: &Loaded, context: Context, letter: char) -> Option<&str> {
    lookup(
        &file.bindings,
        &[context],
        Decoded {
            name: Name::Char(letter),
            ctrl: true,
            shift: false,
            meta: false,
            super_key: false,
        },
    )
}

#[test]
fn metadata_does_not_change_bindings() {
    for schema in [false, true] {
        for docs in [false, true] {
            let mut file = json!({"bindings":[{"context":"Chat","bindings":{"ctrl+g":null,"ctrl+e":"chat:externalEditor"}}]});
            if schema {
                file["$schema"] = json!("ignored");
            }
            if docs {
                file["$docs"] = json!("ignored");
            }
            let loaded = parse(&file.to_string(), Platform::Windows);
            assert!(loaded.diagnostics.is_empty());
            assert_eq!(action(&loaded, Context::Chat, 'g'), None);
            assert_eq!(
                action(&loaded, Context::Chat, 'e'),
                Some("chat:externalEditor")
            );
        }
    }
}

#[test]
fn last_mapping_wins_in_its_own_context() {
    for case in ["duplicate", "repeated"] {
        assert_eq!(
            action(&load(case), Context::Chat, 'e'),
            Some("chat:externalEditor")
        );
    }
    let loaded = parse(
        r#"{"bindings":[
        {"context":"Chat","bindings":{"ctrl+e":"chat:externalEditor","ctrl+g":"command:clear"}},
        {"context":"Global","bindings":{"ctrl+e":"app:exit","ctrl+g":"command:clear"}},
        {"context":"Chat","bindings":{"control+e":null,"ctrl+g":"chat:bogus"}}
    ]}"#,
        Platform::Windows,
    );
    assert_eq!(action(&loaded, Context::Chat, 'e'), None);
    assert_eq!(action(&loaded, Context::Global, 'e'), Some("app:exit"));
    assert_eq!(action(&loaded, Context::Chat, 'g'), Some("command:clear"));
    assert_eq!(action(&loaded, Context::Global, 'g'), None);
    assert_eq!(
        action(&load("action"), Context::Chat, 'g'),
        Some("chat:externalEditor")
    );
}

#[test]
fn structural_errors_and_malformed_files_keep_defaults() {
    let mut failures = Vec::new();
    for (case, kind, message, suggestion) in [
        (
            "noarray",
            "parse_error",
            r#"keybindings.json must have a "bindings" array"#,
            Some(r#"Use format: { "bindings": [ ... ] }"#),
        ),
        (
            "wrong",
            "parse_error",
            r#""bindings" must be an array"#,
            Some(r#"Set "bindings" to an array of keybinding blocks"#),
        ),
        (
            "nonblock",
            "parse_error",
            "Keybinding block 1 is not an object",
            None,
        ),
        (
            "noctx",
            "parse_error",
            r#"Keybinding block 1 missing "context" field"#,
            None,
        ),
        (
            "nokeys",
            "parse_error",
            r#"Keybinding block 1 missing "bindings" field"#,
            None,
        ),
        (
            "type",
            "invalid_action",
            r#"Invalid action for "ctrl+g": must be a string or null"#,
            None,
        ),
        (
            "syntax",
            "parse_error",
            "Couldn't read keybindings.json: JSON Parse error: Unexpected EOF",
            None,
        ),
        (
            "marker",
            "parse_error",
            "Couldn't read keybindings.json: JSON Parse error: Unable to parse JSON string",
            None,
        ),
    ] {
        let loaded = load(case);
        let want = Diagnostic {
            kind,
            severity: Severity::Error,
            message: message.to_owned(),
            suggestion: suggestion.map(str::to_owned),
        };
        if loaded.diagnostics != [want] || loaded.bindings != defaults(Platform::Windows) {
            failures.push((case, loaded.diagnostics));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn issues_include_the_recorded_severity_and_suggestion() {
    let data = recording();
    let mut failures = vec![];
    for (case, kind) in [
        ("context", "invalid_context"),
        ("action", "invalid_action"),
        ("command", "invalid_action"),
        ("empty", "parse_error"),
        ("duplicate", "duplicate"),
        ("repeated", "duplicate"),
        ("reserved", "reserved"),
        ("ctrlC", "reserved"),
        ("ctrlD", "reserved"),
    ] {
        let loaded = load(case);
        let expected: Vec<_> = data["expected"][case]["debug"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|line| line.as_str().unwrap().strip_prefix("[WARN] [keybindings] "))
            .collect();
        let actual: Vec<_> = loaded
            .diagnostics
            .iter()
            .map(|d| {
                assert_eq!(d.kind, kind, "{case}");
                let severity = match d.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                };
                let suggestion = d
                    .suggestion
                    .as_ref()
                    .map(|s| format!(" — {s}"))
                    .unwrap_or_default();
                format!("[{severity}] {}{suggestion}", d.message)
            })
            .collect();
        if expected != actual {
            failures.push((case, expected, actual));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
#[test]
fn external_edits_settle_before_reload_and_deletion_restores_defaults() {
    use crate::adapters::output::profile::tests::Scratch;
    use std::{fs, time::SystemTime};
    let dir = Scratch::new("keybindings");
    let path = dir.0.join("keybindings.json");
    let mut file = Profile::open(path.clone());
    let now = SystemTime::now();
    fs::write(
        &path,
        recording()["expected"]["demo"]["initialFile"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let saved = fs::metadata(&path).unwrap().modified().unwrap();
    file.refresh(saved + Duration::from_millis(499));
    assert_eq!(file.bindings(), table());
    file.refresh(saved + Duration::from_millis(500));
    assert_ne!(file.bindings(), table());
    fs::remove_file(&path).unwrap();
    file.refresh(now + Duration::from_secs(1));
    assert_eq!(file.bindings(), table());
}

#[test]
fn template_reads_back_without_changing_any_default() {
    for platform in [
        Platform::Windows,
        Platform::Wsl,
        Platform::MacOs,
        Platform::Other,
    ] {
        let text = template(platform);
        let loaded = parse(&text, platform);
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let defaults = defaults(platform);
        assert_eq!(loaded.bindings.len(), defaults.len());
        for binding in defaults {
            assert!(loaded.bindings.contains(&binding), "{binding:?}");
        }
    }
}

#[test]
fn explicit_null_masks_a_handler_and_a_chord_prefix() {
    let file = parse(
        r#"{"bindings":[{"context":"Chat","bindings":{"ctrl+g":null,"ctrl+k ctrl+e":"chat:externalEditor"}},{"context":"Chat","bindings":{"ctrl+k ctrl+e":null}}]}"#,
        Platform::Windows,
    );
    let mut chords = Chords::default();
    let mut press = |letter| {
        chords.press(
            &file.bindings,
            &[Context::Chat],
            Decoded {
                name: Name::Char(letter),
                ctrl: true,
                meta: false,
                shift: false,
                super_key: false,
            },
            Instant::now(),
        )
    };
    assert_eq!(press('g'), Resolved::Cancelled);
    assert_eq!(press('k'), Resolved::Unbound);
}

#[test]
fn chat_command_and_modified_keys_reach_the_composer() {
    use crate::adapters::input::tui::{composer::Composer, keys::Key};
    use crate::adapters::output::profile::tests::Scratch;
    let dir = Scratch::new("user-keys");
    let path = dir.0.join("keybindings.json");
    std::fs::write(
        &path,
        r#"{"bindings":[{"context":"Chat","bindings":{
        "ctrl+e":"command:keybindings","shift+backspace":"chat:externalEditor"
    }}]}"#,
    )
    .unwrap();
    let mut composer = Composer::new(Default::default(), None);
    composer.keybindings = Some(Profile::open(path));
    let now = Instant::now();
    assert_eq!(
        composer.bind(&[Context::Chat], Key::CtrlE.decoded().unwrap(), now),
        Resolved::Action {
            action: "command:keybindings",
            chord: false
        }
    );
    let shifted = Decoded {
        shift: true,
        ..Key::Backspace.decoded().unwrap()
    };
    assert_eq!(
        composer.bind(&[Context::Chat], shifted, now),
        Resolved::Action {
            action: "chat:externalEditor",
            chord: false
        }
    );
    assert_eq!(
        composer.bind(&[Context::Chat], Key::Backspace.decoded().unwrap(), now),
        Resolved::Unbound
    );
}

#[test]
fn every_reserved_key_is_diagnosed_even_if_the_terminal_cannot_send_it() {
    for platform in [Platform::Windows, Platform::MacOs] {
        for reserved in reserved(platform) {
            let text = json!({"bindings":[{"context":"Chat","bindings":{(reserved.key):"chat:externalEditor"}}]});
            let loaded = parse(&text.to_string(), platform);
            assert_eq!(
                loaded.diagnostics,
                [Diagnostic {
                    kind: "reserved",
                    severity: reserved.severity,
                    message: format!(r#""{}" may not work: {}"#, reserved.key, reserved.reason),
                    suggestion: None,
                }]
            );
        }
    }
}

// chunk-xp3vtj82.js O: a file that fails the block shape (P) gives one issue; otherwise every
// block is checked (Pn), then repeated keys ($n) and reserved keys (Ln) over every entry, and
// an issue with the type, key and context of an earlier one is dropped.
#[test]
fn combined_faults_follow_the_reference_validator() {
    let hardcoded =
        r#""ctrl+c" may not work: Cannot be rebound - used for interrupt/exit (hardcoded)"#;
    let unknown = |action: &str, key: &str, context: &str| {
        Diagnostic::error(
            "invalid_action",
            format!(r#"Unknown action "{action}" for "{key}"{context} — this binding is ignored"#),
        )
        .suggest(diagnostics::suggestion(action))
    };
    let cases = [
        (
            r#"{"bindings":[{"context":"X","bindings":{"ctrl+g":"chat:bogus","ctrl+c":"chat:externalEditor"}}]}"#,
            vec![
                Diagnostic::error("invalid_context", r#"Unknown context "X""#)
                    .suggest(format!("Valid contexts: {}", diagnostics::CONTEXTS)),
                unknown("chat:bogus", "ctrl+g", ""),
                Diagnostic::error("reserved", hardcoded),
            ],
        ),
        (
            r#"{"bindings":[{"context":"Chat","bindings":{"ctrl++e":"chat:bogus"}}]}"#,
            vec![
                Diagnostic::error("parse_error", r#"Empty key part in "ctrl++e""#)
                    .suggest(r#"Remove extra "+" characters"#),
                unknown("chat:bogus", "ctrl++e", " in Chat"),
            ],
        ),
        (
            r#"{"bindings":[{"context":"Global","bindings":{"ctrl+g":"command:a b"}}]}"#,
            vec![Diagnostic::warning(
                "invalid_action",
                r#"Command binding "command:a b" for "ctrl+g": a command name can only contain letters, numbers, colons, hyphens, and underscores"#.into(),
            )],
        ),
        (
            r#"{"bindings":[{"context":"Chat","bindings":{"ctrl+e":"bogus:x"}},{"context":"Chat","bindings":{"ctrl+e":"chat:externalEditor"}}]}"#,
            vec![
                unknown("bogus:x", "ctrl+e", " in Chat"),
                Diagnostic::warning("duplicate", r#"Duplicate binding "ctrl+e" in Chat context"#.into())
                    .suggest(r#"Previously bound to "bogus:x". Only the last binding will be used."#),
            ],
        ),
        (
            r#"{"bindings":[{"context":"Chat","bindings":{"ctrl+c":"chat:externalEditor"}},{"context":"Chat","bindings":{"ctrl+c":"chat:externalEditor"}}]}"#,
            vec![Diagnostic::error("reserved", hardcoded)],
        ),
        (
            r#"{"bindings":[{}]}"#,
            vec![Diagnostic::error(
                "parse_error",
                r#"Keybinding block 1 missing "context" field"#,
            )],
        ),
        (
            r#"{"bindings":[{"context":"X","bindings":{"ctrl+e":"chat:externalEditor","ctrl+e ":"x"}},5]}"#,
            vec![Diagnostic::error(
                "parse_error",
                "Keybinding block 2 is not an object",
            )],
        ),
    ];
    let mut failures = Vec::new();
    for (text, want) in &cases {
        let loaded = parse(text, Platform::Windows);
        if loaded.diagnostics != *want {
            failures.push((text, loaded.diagnostics));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    // The unknown action is ignored, and the later block's action takes the key.
    let loaded = parse(cases[3].0, Platform::Windows);
    assert_eq!(
        action(&loaded, Context::Chat, 'e'),
        Some("chat:externalEditor")
    );
}

// chunk-xp3vtj82.js Pn and L: an action of the reference's list (chunk-z0vtgbmd.js ZLt) is
// known even without a default key, and a deprecated name (p) binds the name it maps to (S).
#[test]
fn every_action_of_the_reference_list_is_known() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Global","bindings":{
        "ctrl+q":"app:redraw","ctrl+r":"selection:clear","ctrl+y":"messageSelector:up"}}]}"#,
        Platform::Windows,
    );
    assert_eq!(loaded.diagnostics, []);
    assert_eq!(action(&loaded, Context::Global, 'q'), Some("app:redraw"));
    assert_eq!(
        action(&loaded, Context::Global, 'r'),
        Some("selection:clear")
    );
    assert_eq!(
        action(&loaded, Context::Global, 'y'),
        Some("select:previous")
    );
    // Sn looks for the nearest name over the whole list.
    let loaded = parse(
        r#"{"bindings":[{"context":"Global","bindings":{"ctrl+q":"app:redrw","x":"voice:pushToTalk"}}]}"#,
        Platform::Windows,
    );
    assert_eq!(
        loaded.diagnostics,
        [
            Diagnostic::error(
                "invalid_action",
                r#"Unknown action "app:redrw" for "ctrl+q" in Global — this binding is ignored"#
            )
            .suggest(r#"Did you mean "app:redraw"?"#),
            Diagnostic::warning(
                "invalid_action",
                r#"Binding "x" to voice:pushToTalk prints into the input during warmup; use space or a modifier combo like meta+k"#.into()
            ),
        ]
    );
}

// chunk-xp3vtj82.js j names the block's context only when "context" comes before its
// "bindings" with no brace between them, and "unknown" otherwise.
#[test]
fn a_repeated_key_names_the_context_written_before_it() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Chat","bindings":{"ctrl+g":null}},
        {"bindings":{"ctrl+e":null,"ctrl+e":"chat:externalEditor"},"context":"Global"}]}"#,
        Platform::Windows,
    );
    assert_eq!(
        loaded.diagnostics,
        [Diagnostic::warning(
            "duplicate",
            r#"Duplicate key "ctrl+e" in unknown bindings"#.into()
        )
        .suggest(
            "This key appears multiple times in the same context. \
             JSON uses the last value, earlier values are ignored."
        )]
    );
}

#[test]
fn duplicate_properties_survive_rebinding_in_the_same_context() {
    let loaded = parse(
        r#"{"bindings":[
        {"context":"Chat","bindings":{"ctrl+e":null,"ctrl+e":"chat:stash"}},
        {"context":"Chat","bindings":{"ctrl+e":"chat:undo","ctrl+e":null}}
    ]}"#,
        Platform::Windows,
    );
    let messages: Vec<_> = loaded
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            r#"Duplicate key "ctrl+e" in Chat bindings"#,
            r#"Duplicate key "ctrl+e" in Chat bindings"#,
            r#"Duplicate binding "ctrl+e" in Chat context"#,
        ]
    );
    assert_eq!(action(&loaded, Context::Chat, 'e'), None);
}

#[test]
fn aliases_are_checked_even_for_keys_the_terminal_cannot_send() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Chat","bindings":{
        "caps-lock":null,"caps":"chat:undo","del":null,"delete":"chat:stash"
    }}]}"#,
        Platform::Windows,
    );
    let messages: Vec<_> = loaded
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            r#"Duplicate binding "caps" in Chat context"#,
            r#"Duplicate binding "delete" in Chat context"#,
            r#""caps-lock" may not work: Caps Lock is not delivered to terminal applications"#,
            r#""caps" may not work: Caps Lock is not delivered to terminal applications"#,
        ]
    );
}

#[test]
fn empty_action_is_unknown_but_cannot_shadow_a_binding() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Chat","bindings":{"ctrl+e":""}},
        {"context":"Chat","bindings":{"ctrl+e":"chat:stash"}}]}"#,
        Platform::Windows,
    );
    assert_eq!(loaded.diagnostics.len(), 1);
    assert_eq!(loaded.diagnostics[0].kind, "invalid_action");
    assert_eq!(action(&loaded, Context::Chat, 'e'), Some("chat:stash"));
}

#[test]
fn ignored_patterns_do_not_trigger_voice_or_duplicate_warnings() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Chat","bindings":{"x typo+k":"voice:pushToTalk"}},
        {"context":"Chat","bindings":{"x typo+k":"chat:undo","ctrl+ k":null}}]}"#,
        Platform::Windows,
    );
    assert_eq!(loaded.diagnostics, []);
}

#[test]
fn a_non_ascii_typo_still_suggests_the_nearest_action() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Global","bindings":{"q":"app:redr界w"}}]}"#,
        Platform::Windows,
    );
    assert_eq!(
        loaded.diagnostics[0].suggestion.as_deref(),
        Some(r#"Did you mean "app:redraw"?"#)
    );
}

#[test]
fn reserved_checks_use_the_parsed_press() {
    for (key, kind) in [("ctrl+c+", "parse_error"), ("ctrl+ctrl+c", "reserved")] {
        let file = json!({"bindings":[{"context":"Chat","bindings":{(key):null}}]});
        let loaded = parse(&file.to_string(), Platform::Windows);
        assert_eq!(loaded.diagnostics.len(), 1, "{key}");
        assert_eq!(loaded.diagnostics[0].kind, kind, "{key}");
    }
}

#[test]
fn brace_keys_do_not_hide_repeated_properties() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Chat","bindings":{
        "{":null,"}":null,"ctrl+e":null,"ctrl+e":"chat:stash"
    }}]}"#,
        Platform::Windows,
    );
    assert_eq!(loaded.diagnostics.len(), 1);
    assert_eq!(
        loaded.diagnostics[0].message,
        r#"Duplicate key "ctrl+e" in Chat bindings"#
    );
}

fn bindings_recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/terminal/question-bindings-120x40.json"
    ))
    .unwrap()
}

// The recording binds image paste to the Windows default. Exercise the same
// rebinding and unbinding against the current platform's default.
fn paste_key() -> &'static str {
    if Platform::current() == Platform::Windows {
        "alt+v"
    } else {
        "ctrl+v"
    }
}

fn paste_recording() -> Value {
    serde_json::from_str(
        &bindings_recording()
            .to_string()
            .replace("alt+v", paste_key()),
    )
    .unwrap()
}

/// tests/fixtures/terminal/question-bindings-120x40.json, notices: the empty clipboard's notice
/// names the last binding of `chat:imagePaste` in Chat that no later binding of the same keys
/// shadows (chunk-xp3vtj82.js `yan`), the empty string when the profile unbound every one
/// (c-global, and c-none, where no key can show it), and nothing for an action no binding names
/// (chunk-qzyq0dqz.js `_w`, whose caller then names `ctrl+v`).
#[test]
fn the_paste_notice_names_the_last_binding_left() {
    use crate::adapters::output::profile::tests::Scratch;
    let recording = paste_recording();
    let dir = Scratch::new("paste-notice");
    let path = dir.0.join("keybindings.json");
    for (case, notice) in recording["expected"]["notices"].as_object().unwrap() {
        let _ = std::fs::remove_file(&path);
        let profile = &recording["profiles"][notice["profile"].as_str().unwrap_or("")];
        if !profile.is_null() {
            std::fs::write(&path, profile.to_string()).unwrap();
        }
        let file = Profile::open(path.clone());
        let shown: Vec<&str> = (notice["keys"].as_array().unwrap().iter())
            .filter_map(|key| key["notice"].as_str())
            .map(|row| row.trim_start())
            .map(|row| &row["no image in clipboard · ".len()..row.len() - " to paste images".len()])
            .collect();
        let named = named(file.bindings(), "chat:imagePaste", Context::Chat);
        match shown.first() {
            Some(key) => {
                assert!(shown.iter().all(|other| other == key), "{case}");
                assert_eq!(named.as_deref(), Some(*key), "{case}");
            }
            // c-none: every binding of it is unbound, which only the source shows.
            None => assert_eq!(named.as_deref(), Some(""), "{case}"),
        }
    }
    assert_eq!(named(table(), "chat:noSuchAction", Context::Chat), None);
    assert_eq!(named(table(), "chat:imagePaste", Context::Global), None);
}

/// The notice follows the file as it is edited and deleted while the shell runs (the reader
/// refreshes it before a key is read; keybindings.json written by an editor).
#[test]
fn the_paste_notice_follows_a_live_edit_and_a_deletion() {
    use crate::adapters::output::profile::tests::Scratch;
    use std::time::SystemTime;
    let recording = paste_recording();
    let dir = Scratch::new("paste-notice-live");
    let path = dir.0.join("keybindings.json");
    let mut file = Profile::open(path.clone());
    let key = |file: &Profile| named(file.bindings(), "chat:imagePaste", Context::Chat);
    assert_eq!(key(&file).as_deref(), Some(paste_key()));
    let later = || SystemTime::now() + Duration::from_secs(5);
    for (profile, want) in [
        ("rebound", "ctrl+k ctrl+e"),
        ("shadow", paste_key()),
        ("both", "ctrl+k ctrl+e"),
        ("none", ""),
    ] {
        std::fs::write(&path, recording["profiles"][profile].to_string()).unwrap();
        file.refresh(later());
        assert_eq!(key(&file).as_deref(), Some(want), "{profile}");
    }
    std::fs::remove_file(&path).unwrap();
    file.refresh(later());
    assert_eq!(key(&file).as_deref(), Some(paste_key()));
}

/// A binding written again in a later block is the later one (chunk-xp3vtj82.js `fn` shadows
/// the earlier), so it is the last binding a hint names.
#[test]
fn a_binding_written_again_is_the_last_one() {
    let loaded = parse(
        r#"{"bindings":[
        {"context":"Chat","bindings":{"ctrl+k ctrl+e":"chat:imagePaste"}},
        {"context":"Chat","bindings":{"alt+v":"chat:imagePaste"}},
        {"context":"Chat","bindings":{"ctrl+k ctrl+e":"chat:imagePaste"}}]}"#,
        Platform::Windows,
    );
    assert_eq!(
        names(&loaded.bindings, "chat:imagePaste", Context::Chat),
        [
            if cfg!(target_os = "macos") {
                "opt+v"
            } else {
                "alt+v"
            },
            "ctrl+k ctrl+e"
        ]
    );
}

/// Dialog hints use NO/vNa, the paste notice uses San/Fte/Kn (chunk-xp3vtj82.js).
#[test]
fn select_profile_and_paste_notice_spell_modifiers_for_their_surface() {
    let loaded = parse(
        r#"{"bindings":[
            {"context":"Select","bindings":{"escape":null,"meta+x":"select:cancel"}},
            {"context":"Attachments","bindings":{"shift+meta+v":"attachments:remove"}},
            {"context":"Chat","bindings":{"meta+x super+v":"chat:imagePaste"}}
        ]}"#,
        Platform::Windows,
    );
    let table = &loaded.bindings;
    assert_eq!(names(table, "select:cancel", Context::Select), ["meta+x"]);
    assert_eq!(
        named(table, "attachments:remove", Context::Attachments).as_deref(),
        Some("shift+meta+v")
    );
    assert_eq!(
        named(table, "chat:imagePaste", Context::Chat).as_deref(),
        Some(if cfg!(target_os = "macos") {
            "opt+x cmd+v"
        } else {
            "alt+x super+v"
        })
    );
}

/// How a hint writes keys (chunk-xp3vtj82.js `vNa`, `en`).
#[test]
fn hints_write_keys_as_the_reference_does() {
    let loaded = parse(
        r#"{"bindings":[{"context":"Attachments","bindings":{
        "escape":null,"enter":"attachments:exit","ctrl+shift+up":"attachments:exit",
        "alt+pagedown":"attachments:exit","space":"attachments:exit","ctrl+x tab":"attachments:exit"}}]}"#,
        Platform::Windows,
    );
    assert_eq!(
        names(&loaded.bindings, "attachments:exit", Context::Attachments),
        [
            "↓",
            "Enter",
            "ctrl+shift+↑",
            "alt+PageDown",
            "space",
            "ctrl+x tab"
        ]
    );
    assert_eq!(
        names(table(), "attachments:remove", Context::Attachments),
        ["Backspace", "Delete"]
    );
}
