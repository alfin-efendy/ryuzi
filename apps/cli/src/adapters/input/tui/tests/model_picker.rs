//! Recorded picker input through the shell, with catalog IDs and Provider names (ADR 0001).
use super::*;
use crate::adapters::output::catalog::Effort;
use serde_json::{json, Value};

mod combo_builder;

#[test]
fn go_catalog_waits_for_explicit_discovery_after_sign_in() {
    use crate::adapters::output::opencode::OpenCodeGo;
    let effort = Effort::default();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    effort.go_loopback(listener.local_addr().unwrap().port());
    let store = Memory::default().with(OpenCodeGo::ID, Credential::api_key("test-go-key-0001"));
    let mut chat = Chat::new(
        vec![Arc::new(OpenCodeGo::new(effort.clone()))],
        Box::new(store),
    );
    chat.login(OpenCodeGo::ID).unwrap();
    let (conversation, _) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation.with_effort(effort));
    shell.conversation.open_models(Some(OpenCodeGo::ID));
    let screen = shell.screen().join("\n");
    assert!(
        screen.contains("Catalog not loaded") && !screen.contains("Reloading"),
        "{screen}"
    );
}

#[test]
fn go_cache_restores_the_name_exact_selector_and_advertised_effort_before_refresh() {
    use crate::adapters::output::opencode::OpenCodeGo;
    use std::io::{BufRead, BufReader, Write};

    let scratch = Scratch::new("go-cache");
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let worker = thread::spawn(move || {
        let (mut socket, _) = server.accept().unwrap();
        let lines = BufReader::new(&socket).lines().map(Result::unwrap);
        for _ in lines.take_while(|s| !s.is_empty()) {}
        let body = json!({"object":"list","data":[{"id":"m/x::1","name":"Go Example",
            "capabilities":{"reasoning":{"effort":["adaptive","high"]}}}]})
        .to_string();
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    for restart in [false, true] {
        let effort = Effort::default();
        effort.go_loopback(port);
        let store = Memory::default().with(OpenCodeGo::ID, Credential::api_key("test-go-key-0001"));
        let mut chat = Chat::new(
            vec![Arc::new(OpenCodeGo::new(effort.clone()))],
            Box::new(store),
        );
        chat.login(OpenCodeGo::ID).unwrap();
        let (mut conversation, saves) = talk(chat);
        conversation.use_sign_in_file(scratch.0.join(credentials::FILE));
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, conversation.with_effort(effort));
        open(&mut shell);
        if !restart {
            shell.wait(|s| s.screen().join("\n").contains("1. Go Example"));
            continue;
        }
        let screen = shell.screen().join("\n");
        assert!(
            screen.contains("1. Go Example") && screen.contains("Reloading"),
            "{screen}"
        );
        shell.key(Key::Right);
        assert!(shell.screen().join("\n").contains("adaptive effort"));
        shell.key(Key::Enter);
        assert_eq!(saved(&saves), ["opencode-go::m/x::1"]);
    }
    worker.join().unwrap();
}

#[test]
fn go_catalog_discovery_and_reload_show_names_and_select_exact_ids() {
    use crate::adapters::output::opencode::OpenCodeGo;
    use std::io::{BufRead, BufReader, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let effort = Effort::default();
    effort.go_loopback(server.local_addr().unwrap().port());
    let worker = thread::spawn(move || {
        for data in [
            json!([{"id":"old","name":"Earlier"}]),
            json!([
                {"id":"z/2::exact","name":"Current"},{"id":"a"},
                {"id":"gemini-4-argon","name":"Gemini 4 Argon","recommended_api":"interactions",
                 "api":{"generate-content":{},"interactions":{}}},
                {"id":"interactions-only","name":"Interactions only","api":{"interactions":{}}}
            ]),
            json!([]),
        ] {
            let (mut socket, _) = server.accept().unwrap();
            let mut request = BufReader::new(&socket).lines().map(Result::unwrap);
            assert_eq!(
                request.next().unwrap(),
                "GET /inference/go/v1/models HTTP/1.1"
            );
            for header in request.take_while(|s| !s.is_empty()) {
                assert!(
                    matches!(
                        header.split_once(':').unwrap().0,
                        "User-Agent" | "Host" | "Connection" | "Accept"
                    ),
                    "{header}"
                );
            }
            let body = json!({"object":"list","data":data}).to_string();
            let size = body.len();
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {size}\r\n\r\n{body}").unwrap();
        }
    });
    let store = Memory::default().with(OpenCodeGo::ID, Credential::api_key("test-go-key-0001"));
    let mut chat = Chat::new(
        vec![Arc::new(OpenCodeGo::new(effort.clone()))],
        Box::new(store),
    );
    chat.login(OpenCodeGo::ID).unwrap();
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation.with_effort(effort));
    open(&mut shell);
    shell.wait(|s| s.screen().join("\n").contains("1. Earlier"));
    shell.key(Key::Char('r'));
    shell.wait(|s| s.screen().join("\n").contains("1. Current"));
    let screen = shell.screen().join("\n");
    assert!(!screen.contains("Earlier") && screen.contains("2. a"));
    assert!(
        screen.contains("3. Gemini 4 Argon") && !screen.contains("Interactions only"),
        "{screen}"
    );
    shell.key(Key::Char('1'));
    assert_eq!(saved(&saves), ["opencode-go::z/2::exact"]);
    open(&mut shell);
    shell.key(Key::Char('r'));
    shell.wait(|s| s.screen().join("\n").contains("Catalog unavailable"));
    worker.join().unwrap();
}

#[test]
fn go_device_reload_revokes_stale_ids_and_explains_a_missing_grant() {
    use crate::adapters::output::opencode::OpenCodeGo;
    use std::io::{BufRead, BufReader, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let effort = Effort::default();
    effort.go_loopback(server.local_addr().unwrap().port());
    let worker = thread::spawn(move || {
        for (path, status, data) in [
            ("/zen/go/v1/usage", 200, json!({})),
            (
                "/console/api/v2/config",
                200,
                json!({"providers":{"opencode-go":{"models":{"denied":{"disabled":true}}}}}),
            ),
            (
                "/inference/go/v1/models",
                200,
                json!({"object":"list","data":[{"id":"denied"},{"id":"allowed"}]}),
            ),
            (
                "/zen/go/v1/usage",
                403,
                json!({"message":"private@example.invalid"}),
            ),
        ] {
            let (mut socket, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&socket);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
            }
            assert!(head.starts_with(&format!("GET {path} HTTP/1.1")));
            let body = data.to_string();
            write!(socket,"HTTP/1.1 {status} reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let mut key = Credential::oauth(
        json!({"plan_provider":"opencode-go","access_token":"test-go-access",
        "refresh_token":"test-go-refresh","client_id":"opencode-cli","org_id":"test-org",
        "server":"https://opencode.ai/console","expires_at":u64::MAX}),
        Some("test-account".into()),
    )
    .unwrap();
    key.revision = Some("test-revision".into());
    let store = Memory::default().with(OpenCodeGo::ID, key);
    let mut chat = Chat::new(
        vec![Arc::new(OpenCodeGo::new(effort.clone()))],
        Box::new(store),
    );
    chat.login(OpenCodeGo::ID).unwrap();
    let (conversation, _) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation.with_effort(effort));
    open(&mut shell);
    shell.wait(|s| s.screen().join("\n").contains("1. allowed"));
    assert!(!shell.screen().join("\n").contains("denied"));
    shell.key(Key::Char('r'));
    shell.wait(|s| s.screen().join("\n").contains("unavailable"));
    let screen = shell.screen().join("\n");
    assert!(!screen.contains("1. allowed") && !screen.contains("private@example.invalid"));
    assert!(screen.contains("OpenCode Go grant unavailable"), "{screen}");
    worker.join().unwrap();
}

#[test]
fn go_device_reload_reports_a_failed_catalog_as_the_catalog() {
    use crate::adapters::output::opencode::OpenCodeGo;
    use std::io::{BufRead, BufReader, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let effort = Effort::default();
    effort.go_loopback(server.local_addr().unwrap().port());
    let config = json!({"providers":{"opencode-go":{"models":{"allowed":{}}}}});
    let worker = thread::spawn(move || {
        for (path, status, data) in [
            ("/zen/go/v1/usage", 200, json!({})),
            ("/console/api/v2/config", 200, config.clone()),
            (
                "/inference/go/v1/models",
                200,
                json!({"object":"list","data":[{"id":"allowed"}]}),
            ),
            ("/zen/go/v1/usage", 200, json!({})),
            ("/console/api/v2/config", 200, config),
            ("/inference/go/v1/models", 503, json!({})),
        ] {
            let (mut socket, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&socket);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
            }
            assert!(head.starts_with(&format!("GET {path} HTTP/1.1")));
            let body = data.to_string();
            write!(socket,"HTTP/1.1 {status} reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let mut key = Credential::oauth(
        json!({"plan_provider":"opencode-go","access_token":"test-go-access",
        "refresh_token":"test-go-refresh","client_id":"opencode-cli","org_id":"test-org",
        "server":"https://opencode.ai/console","expires_at":u64::MAX}),
        Some("test-account".into()),
    )
    .unwrap();
    key.revision = Some("test-revision".into());
    let store = Memory::default().with(OpenCodeGo::ID, key);
    let mut chat = Chat::new(
        vec![Arc::new(OpenCodeGo::new(effort.clone()))],
        Box::new(store),
    );
    chat.login(OpenCodeGo::ID).unwrap();
    let (conversation, _) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation.with_effort(effort));
    open(&mut shell);
    shell.wait(|s| s.screen().join("\n").contains("1. allowed"));
    shell.key(Key::Char('r'));
    shell.wait(|s| s.screen().join("\n").contains("unavailable"));
    let screen = shell.screen().join("\n");
    assert!(
        screen.contains("Catalog unavailable") && !screen.contains("grant"),
        "{screen}"
    );
    worker.join().unwrap();
}

#[test]
fn go_catalog_reload_keeps_free_active_for_an_identical_id() {
    let free = Recording::new(
        "opencode-free",
        "OpenCode Free",
        &["shared"],
        Some("shared"),
    )
    .shared();
    let go = Recording::new("opencode-go", "OpenCode Go", &["shared"], None).shared();
    let store = Memory::default().with("opencode-go", Credential::api_key("test-go-key-0001"));
    let mut chat = Chat::new(vec![go], Box::new(store));
    chat.register_public(free);
    chat.login("opencode-go").unwrap();
    let (mut conversation, saves) = talk(chat);
    conversation.script_catalogs(|p, _| Some(vec![format!("{p}::shared")]));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    shell.key(Key::Char('r'));
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    let rows = shell.screen().join("\n");
    assert!(
        rows.contains("OpenCode Free") && rows.contains("OpenCode Go"),
        "{rows}"
    );
    assert!(
        rows.contains("1. shared ✔") && rows.contains("2. shared"),
        "{rows}"
    );
    shell.key(Key::Char('2'));
    assert_eq!(saved(&saves), ["opencode-go::shared"]);
}

const IDS: [&str; 5] = ["example-model-primary", "two", "three", "four", "five"];

fn picker(boot: &mut Boot) -> (Shell<'_>, Arc<Recording>, Saved) {
    picker_with_output(boot, 0)
}

pub(super) fn picker_with_output(
    boot: &mut Boot,
    tokens: u64,
) -> (Shell<'_>, Arc<Recording>, Saved) {
    picker_over(boot, &IDS, tokens)
}

/// [`picker_with_output`] over the Models `ids`, the first of them the Provider's default.
pub(super) fn picker_over<'a>(
    boot: &'a mut Boot,
    ids: &[&str],
    tokens: u64,
) -> (Shell<'a>, Arc<Recording>, Saved) {
    let mut provider = Recording::new("anthropic", "Anthropic", ids, Some(ids[0]));
    provider.output_tokens = tokens;
    let provider = provider.shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let (conversation, saves) = talk(chat);
    let mut config = json!({});
    for id in ids {
        config["modelSettings"][format!("anthropic::{id}")] = json!({
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "defaultEffort": "medium"
        });
    }
    let mut conversation = conversation.with_effort(Effort::from_settings(&config));
    if tokens > 0 {
        let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(|_| None, false));
        let actions = Actions::new(Policy::default(), read_places(), effects);
        conversation = conversation.with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    }
    (shell(boot, conversation), provider, saves)
}

fn fixture(name: &str) -> Value {
    let path = format!("../../tests/fixtures/selection/model-picker-{name}-120x40.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

// The recorded frame surrounds provider groups and the final builder row.
fn check(shell: &Shell, active: usize, focus: usize, level: usize, expanded: bool) {
    let empty = &fixture("empty")["steps"][1]["rows"];
    let effort = &fixture("effort")["effortLevels"][level];
    let mut rows = vec![
        empty["26"]
            .as_str()
            .unwrap()
            .replace("{overlineFullWidth}", &"▔".repeat(WIDTH)),
        empty["27"].as_str().unwrap().into(),
        empty["28"].as_str().unwrap().into(),
        String::new(),
    ];
    rows.push("  Anthropic · Default".into());
    for (i, id) in IDS.iter().enumerate() {
        let n = i + 1;
        let mark = if focus == n { "❯" } else { " " };
        let tick = if active == n { " ✔" } else { "" };
        let label = format!("  {mark} {n}. {id}{tick}");
        rows.push(label);
    }
    rows.push(String::new());
    rows.insert(rows.len() - 1, "  Combos".into());
    rows.insert(rows.len() - 1, "    6. New combo…".into());
    rows.push(effort["row"].as_str().unwrap().into());
    if expanded {
        rows.push(effort["extraRow"].as_str().unwrap_or_default().into());
    }
    rows.push(String::new());
    let max = if level == 4 {
        " · Max is for this session only"
    } else {
        ""
    };
    rows.push(format!("  / to filter · r to reload catalogs{max}"));
    rows.push(empty["39"].as_str().unwrap().into());
    assert_eq!(shell.rows(HEIGHT - rows.len(), HEIGHT - 1), rows);
}

pub(super) fn open(shell: &mut Shell) {
    let count = shell.transcript.len();
    let effects = shell.enter("/model");
    assert!(shell.conversation.modal());
    // As with typed commands, consecutive identical lines share a history entry.
    if matches!(shell.transcript.last(), Some(Entry::Submitted { line, .. }) if line == "/model") {
        assert!(effects.is_empty());
    } else {
        assert_eq!(effects, [Effect::History("/model".into())]);
    }
    assert_eq!(shell.transcript.len(), count);
    assert!(shell.composer.draft().is_empty());
}

#[test]
fn windows_terminal_modified_return_does_not_choose_a_model() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = picker(&mut boot);
    open(&mut shell);
    for sequence in ["\x1b[13;2u", "\x1b[13;3u", "\x1b[13;5u", "\x1b[13;6u"] {
        for input in keys::Parser::default().push(sequence) {
            shell.input(input, Instant::now(), WIDTH, HEIGHT);
        }
        assert!(shell.conversation.modal(), "{sequence:?}");
    }
}

#[test]
fn windows_terminal_model_search_reads_return_before_the_list() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = picker(&mut boot);
    open(&mut shell);
    for input in keys::Parser::default().push("/two\x1b[13;2u") {
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    assert!(shell.conversation.modal());
    let rows = shell.screen();
    assert!(rows.iter().any(|row| row.contains("two")));
    assert!(!rows.iter().any(|row| row.contains("Filter  two▏")));
    assert!(!rows.iter().any(|row| row.contains("three")));
    shell.key(Key::Enter);
    assert!(!shell.conversation.modal());
}

#[test]
fn windows_terminal_return_in_an_empty_model_filter_accepts() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = picker(&mut boot);
    open(&mut shell);
    for input in keys::Parser::default().push("/\x1b[13;2u") {
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    assert!(!shell.conversation.modal());
}

#[test]
fn windows_terminal_model_search_deletes_a_word() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = picker(&mut boot);
    open(&mut shell);
    for input in keys::Parser::default().push("/two words\x1b[127;5u") {
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Filter  two ▏")));
}

#[test]
fn esc_returns_to_composer_after_help_model_and_effort() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = picker(&mut boot);
    check_panel_footers(&mut shell, DEFAULT_FOOTER);
}

pub(super) fn check_panel_footers(shell: &mut Shell, composer_footer: &str) {
    let effort: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/selection/effort-command-120x40.json"
    ))
    .unwrap();
    for (command, title, footer) in [
        ("/help", "Help  General", "  ←/→ to switch · Esc to close"),
        (
            "/model",
            "Select model",
            "  ↑/↓ to navigate · s to use this session only · Enter to save · Esc to cancel",
        ),
        (
            "/effort",
            effort["panel"]["rows"]["32"].as_str().unwrap(),
            effort["panel"]["rows"]["39"].as_str().unwrap(),
        ),
    ] {
        shell.enter(command);
        let screen = shell.screen();
        assert!(shell.conversation.modal());
        assert!(screen.iter().any(|row| row.contains(title)), "{command}");
        assert_eq!(screen[39], footer, "{command}");
        shell.key(Key::Esc);
        assert!(!shell.conversation.modal());
        assert_eq!(shell.screen()[39], composer_footer, "{command}");
        assert!(shell.composer.draft().is_empty());
        assert_eq!(shell.inverse(), [(37, 2)]);
    }
}

#[test]
fn empty_catalog_and_unlisted_effort_have_no_invented_values() {
    let mut boot = Boot::default();
    let (conversation, saves) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    assert!(shell
        .screen()
        .iter()
        .any(|s| s.contains("Sign in through /connect")));
    shell.key(Key::Enter);
    assert!(shell.screen().contains(&"  New combo".into()));
    shell.key(Key::Esc);
    assert!(shell.screen().contains(&"  Select model".into()));
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/model", "Kept no model selected"))
    );
    shell.login_recording("anthropic");
    open(&mut shell);
    let screen = shell.screen();
    assert!(!screen.iter().any(|line| line.contains("to adjust")));
    shell.key(Key::Right);
    assert_eq!(shell.screen(), screen);
    assert!(saved(&saves).is_empty());
}

#[test]
fn running_turn_keeps_the_existing_wait_receipt() {
    let (first, release) = anthropic().gated(&["Hi."]);
    let second = openai().shared();
    let mut chat = chat(&[first.shared(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.enter("First prompt.");
    open(&mut shell);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model",
            "Kept model as anthropic-default · Run /model again once the reply ends"
        ))
    );
    assert!(saved(&saves).is_empty());
    assert!(second.requests().is_empty());
    drop(release);
    shell.wait(|shell| !shell.conversation.busy());
}

fn arrows(shell: &mut Shell, step: &Value) {
    for key in step["input"]["keys"].as_array().unwrap() {
        shell.key(match key.as_str().unwrap() {
            "Down" => Key::Down,
            "Up" => Key::Up,
            "Left" => Key::Left,
            "Right" => Key::Right,
            _ => unreachable!(),
        });
    }
}

#[test]
fn equal_ids_filter_session_and_digit() {
    let first = Recording::new("anthropic", "Anthropic", &["shared"], Some("shared")).shared();
    let second = Recording::new("openai", "OpenAI", &["shared"], Some("shared")).shared();
    let mut chat = chat(&[first.clone(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    assert_eq!(
        shell
            .screen()
            .iter()
            .filter(|r| r.contains(". shared"))
            .count(),
        2
    );
    for c in "/openai".chars() {
        shell.key(Key::Char(c));
    }
    assert_eq!(
        shell
            .screen()
            .iter()
            .filter(|r| r.contains(". shared"))
            .count(),
        1
    );
    shell.key(Key::Esc);
    assert!(shell.conversation.modal());
    shell.key(Key::Char('s'));
    assert!(!shell.conversation.modal());
    assert!(saved(&saves).is_empty());
    open(&mut shell);
    assert!(shell.screen().contains(&"  ❯ 2. shared ✔".into()));
    shell.key(Key::Char('1'));
    assert_eq!(saved(&saves), ["anthropic::shared"]);
    open(&mut shell);
    shell.key(Key::Char('2'));
    assert_eq!(saved(&saves)[1], "openai::shared");
    shell.prompt("Hello");
    assert_eq!(second.requests().len(), 1);
    assert!(first.requests().is_empty());
}

#[test]
fn opencode_free_reload_offers_models_without_selecting_one() {
    let sources = ModelSources {
        option: None,
        environment: None,
        settings: [None, None, None],
    };
    let (save, saves) = saving(None);
    let mut conversation = launched(chat(&[]), sources, None, None, save);
    conversation.script_catalogs(|p, _| {
        (p == "opencode-free").then(|| vec!["opencode-free::sample".into()])
    });
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    let rows = shell.screen().join("\n");
    assert!(rows.contains("OpenCode Free · Public"), "{rows}");
    shell.key(Key::Char('r'));
    shell.wait(|s| s.screen().iter().any(|r| r.contains(". sample")));
    assert_eq!(shell.conversation.model_label(), None);
    assert!(saved(&saves).is_empty());
    shell.key(Key::Char('1'));
    assert_eq!(saved(&saves), ["opencode-free::sample"]);
}

#[test]
fn picker_shows_a_ready_catalog_while_the_first_provider_is_blocked() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static RELEASE: AtomicBool = AtomicBool::new(false);
    let mut boot = Boot::default();
    let mut chat = chat(&[anthropic().shared(), openai().shared()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (mut conversation, _) = talk(chat);
    conversation.script_catalogs(|provider, stop| {
        if provider == "anthropic" {
            while !RELEASE.load(Ordering::Relaxed) && !stop.is_set() {
                thread::sleep(Duration::from_millis(1));
            }
            return Some(vec!["anthropic::slow".into()]);
        }
        Some(vec!["openai::ready".into()])
    });
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    shell.wait(|s| s.screen().join("\n").contains(". ready"));
    let partial = shell.screen().join("\n");
    assert!(partial.contains("Reloading catalogs…") && !partial.contains(". slow"));
    RELEASE.store(true, Ordering::Relaxed);
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    let rows = shell.screen().join("\n");
    assert!(rows.find(". slow").unwrap() < rows.find(". ready").unwrap());
}

#[test]
fn picker_shows_a_failure_while_the_last_provider_is_blocked() {
    let mut boot = Boot::default();
    let mut chat = chat(&[anthropic().shared(), openai().shared()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, _) = talk(chat);
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    shell.conversation.script_catalogs(|provider, stop| {
        if provider == "anthropic" {
            return None;
        }
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(1));
        }
        Some(vec!["openai::late".into()])
    });
    shell.key(Key::Char('r'));
    shell.wait(|s| s.screen().join("\n").contains("Catalog unavailable"));
    assert!(shell.screen().join("\n").contains("Reloading catalogs…"));
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    shell
        .conversation
        .script_catalogs(|p, _| Some(vec![format!("{p}::fresh")]));
    open(&mut shell);
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    let rows = shell.screen().join("\n");
    assert!(
        rows.contains(". fresh") && !rows.contains(". late"),
        "{rows}"
    );
}

#[test]
fn partial_reload_and_cancel_preserve_last_good_rows() {
    let mut boot = Boot::default();
    let first = anthropic().shared();
    let second = openai().shared();
    let mut chat = chat(&[first.clone(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (mut conversation, saves) = talk(chat);
    conversation.script_catalogs(|p, _| (p == "openai").then(|| vec!["openai::fresh".into()]));
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    shell.key(Key::Char('r'));
    shell.wait(|s| s.screen().iter().any(|r| r.contains(". fresh")));
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    let before = shell.conversation.panel(WIDTH).unwrap();
    assert_eq!(
        before
            .iter()
            .filter(|r| r.contains("Catalog unavailable"))
            .count(),
        1
    );
    shell.conversation.script_catalogs(|_, stop| {
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(1));
        }
        Some(vec!["openai::late".into()])
    });
    shell.key(Key::Char('r'));
    assert!(shell.screen().iter().any(|r| r.contains("Reloading")));
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    shell.tick(Instant::now());
    open(&mut shell);
    assert_eq!(shell.conversation.panel(WIDTH).unwrap(), before);
    assert!(shell
        .screen()
        .join("\n")
        .contains("Kept model as anthropic-default"));
    shell.conversation.script_catalogs(|_, _| None);
    shell.key(Key::Char('r'));
    shell.wait(|s| {
        s.screen()
            .iter()
            .filter(|r| r.contains("Catalog unavailable"))
            .count()
            == 2
    });
    shell.key(Key::Char('/'));
    shell.conversation.paste("fresh");
    shell.key(Key::Enter);
    assert_eq!(saved(&saves), ["openai::fresh"]);
    assert!(first.requests().is_empty() && second.requests().is_empty());
}

fn with_file<'a>(boot: &'a mut Boot, path: &std::path::Path, ids: &[&str]) -> Shell<'a> {
    let provider = Recording::new("anthropic", "Anthropic", ids, Some(ids[0])).shared();
    let mut chat = chat(&[provider]);
    chat.login("anthropic").unwrap();
    let data: Value = std::fs::read(path)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    let sources = ModelSources {
        option: None,
        environment: None,
        settings: [None, None, data["model"].as_str().map(str::to_owned)],
    };
    let path = path.to_owned();
    let save: Save = Box::new(move |edit| edit.save(&path).map_err(|e| e.to_string()));
    shell(
        boot,
        launched(chat, sources, None, None, save).with_effort(Effort::from_settings(&data)),
    )
}

#[test]
fn file_scope_and_relaunch_for_picker_and_slider() {
    let scratch = Scratch::new("model-effort-save");
    let file = scratch.0.join("settings.json");
    let mut boot = Boot::default();
    let initial = json!({"theme":"auto","modelSettings":{"anthropic::two":{
        "effortLevels":["low","medium","high","max"],"defaultEffort":"medium"
    }}});
    std::fs::write(&file, initial.to_string()).unwrap();
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&file).unwrap()).unwrap();
    for end in [Key::Char('s'), Key::Enter] {
        let mut shell = with_file(&mut boot, &file, &IDS);
        assert!(shell.screen()[2].contains(IDS[0]));
        open(&mut shell);
        for key in [Key::Down, Key::Right, end] {
            shell.key(key);
        }
        assert!(shell.screen()[2].contains("two with high effort"));
        if end == Key::Char('s') {
            assert_eq!(read(), initial);
        }
    }
    let mut expected = initial;
    expected["model"] = json!("anthropic::two");
    expected["modelSettings"]["anthropic::two"]["effortLevel"] = json!("high");
    assert_eq!(read(), expected);
    for end in [Key::Char('s'), Key::Enter] {
        let mut shell = with_file(&mut boot, &file, &IDS);
        assert!(shell.screen()[2].contains("two with high effort"));
        shell.enter("/effort");
        shell.key(Key::Left);
        shell.key(end);
        assert!(shell.screen()[2].contains("two with medium effort"));
        if end == Key::Char('s') {
            assert_eq!(read(), expected);
        }
    }
    expected["modelSettings"]["anthropic::two"]["effortLevel"] = json!("medium");
    assert_eq!(read(), expected);
    let mut shell = with_file(&mut boot, &file, &IDS);
    assert!(shell.screen()[2].contains("two with medium effort"));
    shell.enter("/effort max");
    assert!(shell.screen()[2].contains("with max effort"));
    assert_eq!(read(), expected);
    shell.enter("/effort auto");
    assert!(read()["modelSettings"]["anthropic::two"]
        .get("effortLevel")
        .is_none());
    assert!(!shell.screen()[2].contains("with medium"));
    shell.enter("/effort low");
    assert_eq!(
        read()["modelSettings"]["anthropic::two"]["effortLevel"],
        "low"
    );
    open(&mut shell);
    for key in [Key::Right, Key::Right, Key::Right, Key::Enter] {
        shell.key(key);
    }
    assert!(shell.screen()[2].contains("with max effort"));
    assert_eq!(
        read()["modelSettings"]["anthropic::two"]["effortLevel"],
        "low"
    );
}

#[test]
fn digit_recording_saves_alias_or_removes_default_and_relaunches_resolved() {
    let scratch = Scratch::new("model-digit");
    let file = scratch.0.join("settings.json");
    let ids = [
        "claude-opus-5-5",
        "claude-fable-5-2",
        "claude-sonnet-5-5",
        "claude-haiku-5-5",
    ];
    let mut boot = Boot::default();
    for case in fixture("digit-choices")["cases"].as_array().unwrap() {
        std::fs::write(&file, r#"{"model":"sonnet"}"#).unwrap();
        let digit = case["digit"].as_str().unwrap().chars().next().unwrap();
        let mut shell = with_file(&mut boot, &file, &ids);
        open(&mut shell);
        shell.key(Key::Char(digit));
        let expected: Value =
            serde_json::from_str(case["settingsAfter"].as_str().unwrap()).unwrap();
        let saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(saved.get("model"), expected.get("model"));
        let id = ids[(digit.to_digit(10).unwrap() as usize).saturating_sub(2)];
        assert!(shell.screen()[2].contains(id));
        drop(shell);
        let fresh = with_file(&mut boot, &file, &ids);
        assert!(fresh.screen()[2].contains(id));
    }
}

#[test]
fn compatibility_save_preserves_capabilities_and_resolves_effort_on_relaunch() {
    let scratch = Scratch::new("model-alias-effort");
    let file = scratch.0.join("settings.json");
    let ids = ["claude-opus-5-5", "claude-sonnet-5-5"];
    let initial = json!({"modelSettings":{"anthropic::claude-sonnet-5-5":{
        "effortLevels":["medium","high","xhigh"],"defaultEffort":"medium"
    }}});
    std::fs::write(&file, initial.to_string()).unwrap();
    let mut boot = Boot::default();
    let mut shell = with_file(&mut boot, &file, &ids);
    open(&mut shell);
    for key in [Key::Down, Key::Down, Key::Right, Key::Right, Key::Enter] {
        shell.key(key);
    }
    let saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(saved["model"], "sonnet");
    assert_eq!(saved["modelSettings"][ids[1]]["effortLevel"], "xhigh");
    drop(shell);
    let mut fresh = with_file(&mut boot, &file, &ids);
    assert!(fresh.screen()[2].contains("claude-sonnet-5-5 with xhigh effort"));
    open(&mut fresh);
    assert!(fresh
        .screen()
        .contains(&"  ◉ xHigh effort ←/→ to adjust".into()));
    fresh.key(Key::Esc);
    fresh.enter("/effort auto");
    open(&mut fresh);
    assert!(fresh
        .screen()
        .contains(&"  ◐ Medium effort (default) ←/→ to adjust".into()));
}

#[test]
fn failed_combined_write_reports_once_and_still_applies() {
    let scratch = Scratch::new("model-effort-failure");
    let file = scratch.0.join("settings.json");
    std::fs::write(&file,json!({"modelSettings":{"anthropic::two":{"effortLevels":["low","high"],"defaultEffort":"low"}}}).to_string()).unwrap();
    let mut boot = Boot::default();
    let mut shell = with_file(&mut boot, &file, &IDS);
    open(&mut shell);
    std::fs::write(&file, "invalid").unwrap();
    for key in [Key::Down, Key::Right, Key::Enter] {
        shell.key(key);
    }
    assert!(shell.screen()[2].contains("two with high effort"));
    let [Entry::Submitted { result, .. }] = shell.transcript.as_slice() else {
        panic!()
    };
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].matches("couldn't save").count(), 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "invalid");
}

#[test]
fn empty_wrap_cancel_choose_and_reopen() {
    let mut boot = Boot::default();
    let (mut shell, provider, saves) = picker(&mut boot);
    let scratch = Scratch::new("model-picker");
    let path = scratch.0.join("session.jsonl");
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    open(&mut shell);
    check(&shell, 1, 1, 1, false);
    let narrow = shell.screen_at(24, HEIGHT);
    assert!(narrow
        .windows(2)
        .any(|pair| pair.concat() == "  ❯ 1. example-model-primary ✔"));
    for step in &fixture("empty")["steps"].as_array().unwrap()[2..8] {
        arrows(&mut shell, step);
        // Wrap includes the extra New combo row.
        if step["focus"] == 5 {
            assert!(shell.screen().contains(&"  ❯ 6. New combo…".into()));
            continue;
        }
        check(
            &shell,
            1,
            step["focus"].as_u64().unwrap() as usize,
            1,
            false,
        );
    }
    assert!(!path.exists());
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to close");
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(!shell.conversation.modal());
    assert!(shell.key(Key::CtrlC).is_empty());
    let kept = "Kept model as example-model-primary";
    assert_eq!(shell.transcript, [result("/model", kept)]);
    assert!(saved(&saves).is_empty());
    open(&mut shell);
    arrows(&mut shell, &fixture("session-only")["steps"][1]);
    check(&shell, 1, 4, 1, false);
    for key in [Key::Char('9'), Key::Tab, Key::Home] {
        shell.key(key);
        check(&shell, 1, 4, 1, false);
    }
    shell.key(Key::Enter);
    let set = "Set model to four and saved as your default for new sessions";
    assert_eq!(shell.transcript.last(), Some(&result("/model", set)));
    assert_eq!(saved(&saves), ["anthropic::four"]);
    open(&mut shell);
    check(&shell, 4, 4, 1, false);
    assert!(provider.requests().is_empty());
    drop(shell);
    let (_, records) = Writer::open(path, &scratch.0, Entrypoint::Shell).unwrap();
    assert_eq!(
        records,
        [kept, set].map(|text| Record::Command {
            line: "/model".into(),
            result: vec![text.into()],
        })
    );
    assert!(journal::history(&records).is_empty());
}

#[test]
fn switch_pair_reads_survive_polling() {
    for key in [Key::CtrlD, Key::CtrlC] {
        for gap in [799, 800, 801] {
            let mut boot = Boot::default();
            let (mut shell, _, _saves) = picker_with_output(&mut boot, 5);
            shell.prompt("Hello");
            open(&mut shell);
            switch_question(&mut shell);
            shell
                .conversation
                .prompt_frame(conversation::PromptFrame::Visible);
            let mut console = terminal::scripted("");
            console.last_read = Instant::now();
            let first = console.last_read + Duration::from_millis(if gap < 800 { 0 } else { 799 });
            let now = console.last_read + Duration::from_millis(if gap < 800 { 1200 } else { gap });
            shell.console_input(&console, Input::Key(key), first, WIDTH, HEIGHT);
            assert!(shell.screen()[39].contains("again to cancel"));
            shell.tick(now);
            assert_eq!(shell.screen()[39], "  Enter to confirm · Esc to cancel");
            console.last_read += Duration::from_millis(gap);
            shell.console_input(&console, Input::Key(key), now, WIDTH, HEIGHT);
            assert_eq!(
                shell.screen().contains(&"  Switch model?".into()),
                gap >= 800,
                "{key:?} {gap}"
            );
        }
    }
}

#[test]
fn switch_control_keys_cancel_then_confirm_session_only() {
    let mut boot = Boot::default();
    let (mut shell, _, saves) = picker_with_output(&mut boot, 5);
    shell.prompt("Hello");
    open(&mut shell);
    switch_question(&mut shell);
    shell.key(Key::CtrlC);
    shell.key(Key::CtrlD);
    assert_eq!(shell.screen()[39], "  Press Ctrl-D again to cancel");
    shell.key(Key::CtrlC);
    check(&shell, 1, 1, 1, false);
    for (key, hint) in [
        (Key::CtrlC, "  Press Ctrl-C again to cancel"),
        (Key::CtrlD, "  Press Ctrl-D again to cancel"),
    ] {
        switch_question(&mut shell);
        shell.key(Key::CtrlN);
        assert_eq!(shell.screen()[37], "  ❯ 2. No, go back");
        shell.key(Key::CtrlP);
        assert!(shell.screen()[36].contains("❯ 1."));
        shell.key(key);
        assert_eq!(shell.screen()[39], hint);
        let after = Instant::now() + Duration::from_secs(1);
        shell.tick(after);
        assert_eq!(shell.screen()[39], "  Enter to confirm · Esc to cancel");
        shell.input(Input::Key(key), after, WIDTH, HEIGHT);
        shell.input(Input::Key(key), after, WIDTH, HEIGHT);
        check(&shell, 1, 1, 1, false);
    }
    for key in [Key::Down, Key::Right, Key::Char('s')] {
        shell.key(key);
    }
    assert!(shell.screen().contains(&"  Switch model?".into()));
    shell.key(Key::Char('1'));
    assert!(shell.screen()[2].contains("two with high effort"));
    assert!(saved(&saves).is_empty());
}

#[test]
fn switch_digit_two_returns_to_the_active_model() {
    let mut boot = Boot::default();
    let (mut shell, provider, saves) = picker_with_output(&mut boot, 5);
    shell.prompt("Reply with one line.");
    let before = shell.transcript.clone();
    open(&mut shell);
    switch_question(&mut shell);
    shell.key(Key::Char('2'));
    check(&shell, 1, 1, 1, false);
    assert_eq!(shell.transcript, before);
    assert!(saved(&saves).is_empty());
    assert_eq!(provider.requests().len(), 1);
}

// model-switch-confirmation-keys-120x40.json, cases[1]. Ryuzi's catalog IDs
// replace the labels and its default permission mode has no startup notice.
fn switch_question(shell: &mut Shell) {
    for key in [Key::Down, Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/selection/model-switch-confirmation-keys-120x40.json"
    ))
    .unwrap();
    let rows = shell.screen();
    for i in 30..40 {
        let expected = fixture["confirmationRows"][i.to_string()]
            .as_str()
            .unwrap_or_default()
            .replace("{overlineFullWidth}", &"▔".repeat(WIDTH))
            .replace("Sonnet 5.5", IDS[3]);
        assert_eq!(rows[i], expected);
    }
}

#[test]
fn switch_digit_one_applies_immediately() {
    let mut boot = Boot::default();
    let (mut shell, provider, saves) = picker_with_output(&mut boot, 5);
    shell.prompt("Reply with one line.");
    open(&mut shell);
    for cancel in [Key::Char('2'), Key::Enter, Key::Esc] {
        switch_question(&mut shell);
        if cancel == Key::Enter {
            shell.key(Key::Down);
        }
        shell.key(cancel);
        check(&shell, 1, 1, 1, false);
        assert!(saved(&saves).is_empty());
    }
    switch_question(&mut shell);
    shell.key(Key::Char('1'));
    let rows = shell.screen();
    assert_eq!(rows[2], model_row("four · API Usage Billing"));
    assert_eq!(rows[12], "❯ /model");
    assert_eq!(
        rows[13],
        "  ⎿ \u{a0}Set model to four and saved as your default for new sessions"
    );
    assert_eq!(rows[37], "❯\u{a0}");
    assert_eq!(rows[39], DEFAULT_FOOTER);
    assert_eq!(saved(&saves), ["anthropic::four"]);
    assert_eq!(provider.requests().len(), 1);
    shell.prompt("Second prompt.");
    assert_eq!(provider.requests()[1].model, "four");
}

#[test]
fn switch_digits_answer_provider_consent_without_sending() {
    let first = anthropic().shared();
    let second = openai().shared();
    let mut chat = chat(&[first.clone(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.prompt("Original.");
    for digit in ['2', '1'] {
        open(&mut shell);
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.screen()[36], "  ❯ 1. Yes, switch to openai-default");
        if digit == '1' {
            shell.key(Key::Down);
        }
        shell.key(Key::Char(digit));
        assert_eq!(shell.conversation.modal(), digit == '2');
        assert!(second.requests().is_empty());
        if digit == '2' {
            shell.key(Key::Esc);
            assert_eq!(
                shell.transcript.last(),
                Some(&result("/model", "Kept model as anthropic-default"))
            );
            assert!(saved(&saves).is_empty());
        }
    }
    assert_eq!(saved(&saves), ["openai::openai-default"]);
    shell.prompt("Follow up.");
    assert_eq!(second.requests()[0].messages.len(), 3);
}

#[test]
fn populated_cancel_and_cold_choice() {
    let mut boot = Boot::default();
    let (mut shell, provider, _) = picker(&mut boot);
    shell.prompt("Reply with one line.");
    open(&mut shell);
    assert!(shell
        .screen()
        .contains(&"❯ Reply with one line.".to_owned()));
    check(&shell, 1, 1, 1, false);
    for step in &fixture("populated")["steps"].as_array().unwrap()[2..4] {
        arrows(&mut shell, step);
        check(
            &shell,
            1,
            step["focus"].as_u64().unwrap() as usize,
            1,
            false,
        );
    }
    shell.key(Key::Esc);
    open(&mut shell);
    arrows(&mut shell, &fixture("cold-cache")["cases"][0]["steps"][3]);
    check(&shell, 1, 4, 1, false);
    shell.key(Key::Enter);
    assert_eq!(provider.requests().len(), 1);
    shell.prompt("Second prompt.");
    assert_eq!(provider.requests()[1].model, "four");
    assert_eq!(provider.requests()[1].messages.len(), 3);
}

#[test]
fn effort_clamps_discards_and_applies() {
    let mut boot = Boot::default();
    let (mut shell, _, saves) = picker(&mut boot);
    open(&mut shell);
    let steps = &fixture("effort")["steps"];
    for (i, level) in [2, 3, 4, 4, 4, 3, 2, 1, 0, 0, 0].into_iter().enumerate() {
        arrows(&mut shell, &steps[i + 1]);
        check(&shell, 1, 1, level, i >= 2);
    }
    shell.key(Key::Esc);
    assert!(saved(&saves).is_empty());
    open(&mut shell);
    check(&shell, 1, 1, 1, false);
    arrows(&mut shell, &steps[14]);
    check(&shell, 1, 1, 2, false);
    shell.key(Key::Enter);
    assert!(shell.screen()[2].contains("with high effort"));
    open(&mut shell);
    check(&shell, 1, 1, 2, false);
    arrows(&mut shell, &fixture("session-only-effort")["steps"][4]);
    check(&shell, 1, 4, 2, false);
    arrows(&mut shell, &fixture("session-only-effort")["steps"][5]);
    check(&shell, 1, 4, 3, false);
    shell.key(Key::Char('s'));
    assert!(!shell.conversation.modal());
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model",
            "Set model to four for this session only with xhigh effort"
        ))
    );
    assert_eq!(saved(&saves), ["anthropic::example-model-primary"]);
    assert!(shell.screen()[2].contains("four with xhigh effort"));
}

#[test]
fn effort_nondefault_follows_focus_and_reopens() {
    let mut boot = Boot::default();
    let (mut shell, _, saves) = picker(&mut boot);
    open(&mut shell);
    let steps = &fixture("effort-nondefault")["steps"];
    for (i, level) in [1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4, 3].into_iter().enumerate() {
        if i == 7 {
            for (key, focus) in steps[8]["input"]["keys"]
                .as_array()
                .unwrap()
                .iter()
                .zip([3, 2, 1, 2, 3, 4, 5, 4])
            {
                shell.key(if key == "Down" { Key::Down } else { Key::Up });
                check(&shell, 1, focus, 3, false);
            }
            continue;
        }
        let step = &steps[i + 1];
        arrows(&mut shell, step);
        check(
            &shell,
            1,
            step["focus"].as_u64().unwrap() as usize,
            level,
            i >= 8,
        );
    }
    shell.key(Key::Enter);
    assert_eq!(saved(&saves), ["anthropic::four"]);
    assert!(shell.screen()[2].contains("four with xhigh effort"));
    open(&mut shell);
    check(&shell, 4, 4, 3, false);
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/model", "Kept model as four"))
    );
}

#[test]
fn startup_notice_save_or_close() {
    let cases = fixture("save-during-startup-notice");
    for case in cases["cases"].as_array().unwrap() {
        let save = case["name"] == "save";
        let mut boot = Boot::default();
        let (mut shell, _, _) = picker(&mut boot);
        shell
            .composer
            .post_effort(shell.conversation.effort_notice());
        assert!(shell.screen()[35].ends_with("◐ medium · /effort"));
        open(&mut shell);
        shell.key(Key::Right);
        check(&shell, 1, 1, 2, false);
        shell.key(if save { Key::Enter } else { Key::Esc });
        if save {
            assert_eq!(shell.screen()[35], format!("{:>118}", "● high · /effort"));
            shell
                .composer
                .expire(Instant::now() + Duration::from_secs(11));
        }
        // Only save has settled rows. The close timeline records row 35 blank immediately.
        assert_eq!(shell.screen()[35], "");
    }
}

#[test]
fn consent_no_keeps_model_and_effort() {
    let first = anthropic().shared();
    let second = openai().shared();
    let mut chat = chat(&[first.clone(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let effort = Effort::from_settings(&json!({"modelSettings":{
        "openai::openai-default":{"effortLevels":["low","high"],"defaultEffort":"low"}
    }}));
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation.with_effort(effort.clone()));
    shell.prompt("Original.");
    for answer in [false, true] {
        open(&mut shell);
        for key in [Key::Down, Key::Down, Key::Right, Key::Enter] {
            shell.key(key);
        }
        let screen = shell.screen();
        assert!(screen.contains(&"  Switch model?".into()));
        assert_eq!(screen[36], "  ❯ 1. Yes, switch to openai-default");
        assert_eq!(screen[37], "    2. No, go back");
        assert!(saved(&saves).is_empty());
        assert_eq!(effort.selected("openai", "openai-default"), None);
        if !answer {
            shell.key(Key::Down);
        }
        shell.key(Key::Enter);
        assert!(second.requests().is_empty());
        if !answer {
            assert!(shell.conversation.modal());
            shell.key(Key::Esc);
            assert_eq!(
                shell.transcript.last(),
                Some(&result("/model", "Kept model as anthropic-default"))
            );
            assert!(saved(&saves).is_empty());
            assert_eq!(effort.selected("openai", "openai-default"), None);
            shell.prompt("Still here.");
            assert_eq!(first.requests().len(), 2);
        }
    }
    assert_eq!(saved(&saves), ["openai::openai-default"]);
    assert_eq!(
        effort.selected("openai", "openai-default").as_deref(),
        Some("high")
    );
}

#[test]
fn catalog_in_flight_esc_returns_ctrl_c_to_the_draft() {
    for loading in [false, true] {
        let mut boot = Boot::default();
        let (mut shell, _, _) = picker(&mut boot);
        if loading {
            shell.conversation.script_catalogs(|_, _| None);
        }
        for c in "hello world".chars() {
            shell.key(Key::Char(c));
        }
        shell.key(Key::Meta('p'));
        assert!(shell.conversation.modal());
        assert_eq!(shell.screen().join("\n").contains("Reloading"), loading);
        // Only a tick can apply the reply. Send both keys before polling.
        shell.key(Key::Esc);
        let still_open = shell.conversation.modal();
        assert_eq!(shell.composer.draft().text(), "hello world");
        shell.key(Key::CtrlC);
        assert_eq!(
            shell.composer.draft().text(),
            "",
            "loading={loading}, picker open after Esc={still_open}"
        );
        assert!(!still_open);
        shell.tick(Instant::now());
        assert!(!shell.conversation.modal());
        assert!(shell.transcript.is_empty());
    }
}

#[test]
fn catalog_in_flight_keeps_the_filter_and_selection_on_refresh() {
    let mut boot = Boot::default();
    let (mut shell, _, saves) = picker(&mut boot);
    shell.conversation.script_catalogs(|_, _| None);
    open(&mut shell);
    shell.key(Key::Char('/'));
    shell.conversation.paste("two");
    assert!(shell.screen().join("\n").contains("Filter  two▏"));
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    assert!(shell.screen().join("\n").contains("Filter  two▏"));
    shell.key(Key::Esc);
    assert!(shell.conversation.modal());
    shell.key(Key::Enter);
    assert_eq!(saved(&saves), ["anthropic::two"]);
}

#[test]
fn catalog_in_flight_shows_controls_and_accepts_a_choice() {
    let mut boot = Boot::default();
    let (mut shell, _, saves) = picker(&mut boot);
    shell.conversation.script_catalogs(|_, _| None);
    open(&mut shell);
    let rows = shell.screen().join("\n");
    assert!(rows.contains("Enter to save · Esc to cancel"), "{rows}");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert_eq!(saved(&saves), ["anthropic::two"]);
    shell.tick(Instant::now());
    assert!(!shell.conversation.modal());
}

#[test]
fn catalog_in_flight_keeps_the_combo_draft_on_refresh() {
    let scratch = Scratch::new("catalog-combo");
    let file = scratch.0.join(credentials::FILE);
    seed_codex(&file, "private-label", "first");
    let mut boot = Boot::default();
    let mut shell = codex_shell(&mut boot, &file);
    open(&mut shell);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.conversation.paste("daily");
    assert!(shell.screen().join("\n").contains("Name  daily"));
    let cache = scratch.0.join("model-catalogs.json");
    shell.wait(|_| std::fs::read_to_string(&cache).unwrap().contains("fresh"));
    assert!(shell.screen().join("\n").contains("Name  daily"));
    shell.key(Key::Esc);
    assert!(shell.screen().join("\n").contains(". fresh"));
}

#[test]
fn catalog_on_open_loads_once_per_provider_and_only_r_retries_failures() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
    let mut boot = Boot::default();
    let mut chat = chat(&[
        Recording::new("anthropic", "Anthropic", &[], None).shared(),
        Recording::new("openai", "OpenAI", &[], None).shared(),
    ]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (mut conversation, _) = talk(chat);
    conversation.script_catalogs(|p, _| {
        let first = CALLS[usize::from(p == "openai")].fetch_add(1, Ordering::SeqCst) == 0;
        (p == "anthropic" || !first).then(|| vec![format!("{p}::listed")])
    });
    let mut shell = shell(&mut boot, conversation);
    let counts = || CALLS.each_ref().map(|c| c.load(Ordering::SeqCst));
    assert_eq!(counts(), [0, 0]);
    open(&mut shell);
    let screen = shell.screen().join("\n");
    assert!(
        screen.contains("Reloading") && !screen.contains("Catalog not loaded"),
        "{screen}"
    );
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    let screen = shell.screen().join("\n");
    assert!(screen.contains(". listed"));
    assert!(screen.contains("Catalog unavailable · r to retry"));
    shell.key(Key::Esc);
    open(&mut shell);
    assert!(!shell.screen().join("\n").contains("Reloading"));
    assert_eq!(counts(), [1, 1]);
    shell.key(Key::Char('r'));
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    assert_eq!(counts(), [2, 2]);
    assert_eq!(shell.screen().join("\n").matches(". listed").count(), 2);
}

fn codex_shell<'a>(boot: &'a mut Boot, file: &Path) -> Shell<'a> {
    let store = Protected::at(Some(file.to_owned()), Scrambling);
    let provider = Recording::new("openai", "OpenAI", &[], None).shared();
    let mut chat = chat_over(&[provider], Box::new(store));
    chat.login("openai").unwrap();
    let (mut conversation, _) = talk(chat);
    conversation.use_sign_in_file(file.to_owned());
    conversation.script_catalogs(|_, _| Some(vec!["openai::fresh".into()]));
    shell(boot, conversation)
}

fn seed_codex(file: &Path, label: &str, id: &'static str) {
    use credentials::Change;
    let mut store = Protected::at(Some(file.to_owned()), Scrambling);
    let key = Credential::oauth(
        json!({
            "plan_provider":"openai", "access_token":"synthetic-catalog-token"
        }),
        None,
    )
    .unwrap();
    store
        .change("openai", Change::Add(label, &key, false))
        .unwrap();
    store.change("openai", Change::Use(label)).unwrap();
    let mut boot = Boot::default();
    let mut shell = codex_shell(&mut boot, file);
    shell.conversation.script_catalogs(match id {
        "first" => |_, _| {
            Some(vec![
                "openai::first".into(),
                "openai::user@example.test".into(),
                "openai::synthetic-catalog-token".into(),
                "openai::bad\nrow".into(),
            ])
        },
        _ => |_, _| Some(vec!["openai::second".into()]),
    });
    open(&mut shell);
    assert!(!shell.screen().join("\n").contains(". first"));
    shell.wait(|s| s.screen().join("\n").contains(&format!(". {id}")));
}

#[test]
fn catalog_on_open_shows_cached_rows_before_refresh_and_keeps_them_on_failure() {
    let scratch = Scratch::new("catalog-restart");
    let file = scratch.0.join(credentials::FILE);
    seed_codex(&file, "private-label", "first");
    let mut boot = Boot::default();
    {
        let mut shell = codex_shell(&mut boot, &file);
        shell.conversation.script_catalogs(|_, _| None);
        open(&mut shell);
        let rows = shell.screen().join("\n");
        assert!(rows.contains(". first"), "{rows}");
        assert!(rows.contains("Reloading"));
        shell.wait(|s| s.screen().join("\n").contains("Catalog unavailable"));
        assert!(shell.screen().join("\n").contains(". first"));
    }
    let mut shell = codex_shell(&mut boot, &file);
    open(&mut shell);
    assert!(shell.screen().join("\n").contains(". first"));
    shell.wait(|s| s.screen().join("\n").contains(". fresh"));
    assert!(!shell.screen().join("\n").contains(". first"));
}

#[test]
fn catalog_on_open_is_scoped_and_logout_forgets_only_that_account() {
    let scratch = Scratch::new("catalog-accounts");
    let file = scratch.0.join(credentials::FILE);
    seed_codex(&file, "private-label", "first");
    seed_codex(&file, "other-label", "second");
    let mut boot = Boot::default();
    let mut shell = codex_shell(&mut boot, &file);
    open(&mut shell);
    let rows = shell.screen().join("\n");
    assert!(
        rows.contains(". second") && !rows.contains(". first"),
        "{rows}"
    );
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    shell.enter("/logout openai");
    let cache = std::fs::read_to_string(scratch.0.join("model-catalogs.json")).unwrap();
    assert!(cache.contains("first") && !cache.contains("second"));
    let mut store = Protected::at(Some(file), Scrambling);
    store
        .change("openai", credentials::Change::Delete("private-label"))
        .unwrap();
    let cache = std::fs::read_to_string(scratch.0.join("model-catalogs.json")).unwrap();
    assert!(!cache.contains("first"));
}

#[test]
fn catalog_on_open_replaces_malformed_cache_without_private_fields() {
    let scratch = Scratch::new("catalog-malformed");
    let cache = scratch.0.join("model-catalogs.json");
    std::fs::write(&cache, "{").unwrap();
    seed_codex(&scratch.0.join(credentials::FILE), "private-label", "first");
    let text = std::fs::read_to_string(cache).unwrap();
    assert!(text.contains("first"), "{text}");
    assert!(serde_json::from_str::<Value>(&text).is_ok());
    // The listing is keyed by a digest of the account id, sixty-four hexadecimal digits made anew
    // in each run: "bad" is in one of 67 of them, so the dropped id is looked for by "row".
    for private in ["private-label", "@", "synthetic-catalog-token", "row"] {
        assert!(!text.contains(private), "{private}: {text}");
    }
}

#[test]
fn catalog_on_open_feeds_the_combo_editor_but_login_does_not_fetch() {
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat(&[]));
    conversation.script_catalogs(|p, _| Some(vec![format!("{p}::public-choice")]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login opencode-free");
    assert!(!shell.screen().join("\n").contains("Reloading"));
    shell.key(Key::Esc);
    shell.enter("/model");
    shell.wait(|s| !s.screen().join("\n").contains("Reloading"));
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.conversation.paste("daily");
    shell.key(Key::Enter);
    let rows = shell.screen().join("\n");
    assert!(rows.contains("public-choice"), "{rows}");
}

#[test]
fn catalog_on_open_logout_removes_unscoped_listing_even_before_open() {
    let scratch = Scratch::new("catalog-logout");
    let file = scratch.0.join(credentials::FILE);
    let cache = scratch.0.join("model-catalogs.json");
    let mut store = Protected::at(Some(file), Scrambling);
    store
        .change(
            "anthropic",
            credentials::Change::Add("test", &Credential::api_key(ANTHROPIC_KEY), false),
        )
        .unwrap();
    let mut chat = chat_over(&[anthropic().shared()], Box::new(store));
    chat.login("anthropic").unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    std::fs::write(
        &cache,
        r#"{"anthropic":{"fetchedAt":1,"models":[{"id":"old"}]}}"#,
    )
    .unwrap();
    shell.enter("/logout anthropic");
    assert!(!std::fs::read_to_string(cache).unwrap().contains("old"));
}
