//! The Provider panel (`/connect`, `/login`): Provider states, methods, label, key, browser
//! wait, account navigation, Esc levels and the recorded first-screen frame.
use super::super::connect;
use super::*;
use crate::adapters::output::credentials::Change;
use crate::adapters::output::enrollment::{Interactive, SignInUpdate};
use serde_json::Value;

const KEY_ONE: &str = "synthetic-panel-key-one-0123456789";
const KEY_TWO: &str = "synthetic-panel-key-two-9876543210";

fn scratch_store(scratch: &Scratch) -> (PathBuf, Box<dyn CredentialStore>) {
    let file = scratch.0.join(credentials::FILE);
    let store = Box::new(Protected::at(Some(file.clone()), Scrambling));
    (file, store)
}

fn add_account(file: &Path, provider: &str, label: &str, secret: &str) {
    let mut store = Protected::at(Some(file.to_path_buf()), Scrambling);
    store
        .change(
            provider,
            Change::Add(label, &Credential::api_key(secret), false),
        )
        .unwrap();
}

fn panel_rows(shell: &Shell) -> Vec<String> {
    shell.conversation.panel(WIDTH).unwrap()
}

fn provider(id: &str, name: &str, state: connect::State, available: bool) -> connect::Provider {
    connect::Provider {
        id: id.into(),
        name: name.into(),
        state,
        available,
        saved_labels: Vec::new(),
    }
}

#[test]
fn wiring_aliases_share_the_first_screen() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic().shared()])).0);
    shell.enter("/login");
    let expected = panel_rows(&shell);
    shell.key(Key::Esc);
    shell.enter("/connect");
    assert_eq!(panel_rows(&shell), expected);
}

#[test]
fn wiring_provider_operand_selects_accounts_or_methods() {
    let scratch = Scratch::new("connect-operand");
    let (file, store) = scratch_store(&scratch);
    add_account(&file, "anthropic", "work", KEY_ONE);
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(&[anthropic().shared(), openai().shared()], store));
    conversation.use_sign_in_file(file);
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login anthropic");
    assert!(panel_rows(&shell).join("\n").contains("Anthropic accounts"));
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    shell.enter("/login openai");
    assert!(panel_rows(&shell).join("\n").contains("Sign in to OpenAI"));
}

#[test]
fn provider_list_shows_each_state_and_count_without_secrets() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();

    // No access: both rows say Not signed in with no saved accounts.
    let scratch = Scratch::new("connect-no-access");
    let (file, store) = scratch_store(&scratch);
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(&[anthropic.clone(), openai.clone()], store));
    conversation.use_sign_in_file(file);
    let mut shell = super::shell(&mut boot, conversation);
    shell.enter("/login");
    let rows = panel_rows(&shell);
    assert!(
        rows.iter()
            .any(|row| row == "  ❯ 1. Anthropic · Not signed in · 0 saved"),
        "{rows:#?}"
    );
    assert!(
        rows.iter()
            .any(|row| row == "    2. OpenAI · Not signed in · 0 saved"),
        "{rows:#?}"
    );

    // One saved key: the account in use is shown by its label, kind and count.
    let scratch = Scratch::new("connect-one-key");
    let (file, store) = scratch_store(&scratch);
    add_account(&file, "anthropic", "work", KEY_ONE);
    let mut boot = Boot::default();
    let mut chat = chat_over(&[anthropic.clone(), openai.clone()], store);
    chat.login("anthropic").unwrap();
    let (mut conversation, _) = talk(chat);
    conversation.use_sign_in_file(file);
    let mut shell = super::shell(&mut boot, conversation);
    shell.enter("/login");
    let rows = panel_rows(&shell);
    assert!(
        rows.iter()
            .any(|row| row == "  ❯ 1. Anthropic · work · API key · 1 saved"),
        "{rows:#?}"
    );
    assert!(
        rows.iter()
            .any(|row| row == "    2. OpenAI · Not signed in · 0 saved"),
        "{rows:#?}"
    );
    assert!(!rows.join("\n").contains(KEY_ONE));

    // Two accounts for one Provider: the label in use and the saved count, labels only.
    let scratch = Scratch::new("connect-two-accounts");
    let (file, store) = scratch_store(&scratch);
    add_account(&file, "anthropic", "work", KEY_ONE);
    add_account(&file, "anthropic", "personal", KEY_TWO);
    let mut boot = Boot::default();
    let mut chat = chat_over(&[anthropic.clone(), openai.clone()], store);
    chat.login("anthropic").unwrap();
    let (mut conversation, _) = talk(chat);
    conversation.use_sign_in_file(file);
    let mut shell = super::shell(&mut boot, conversation);
    shell.enter("/login");
    let rows = panel_rows(&shell);
    assert!(
        rows.iter()
            .any(|row| row == "  ❯ 1. Anthropic · work · API key · 2 saved"),
        "{rows:#?}"
    );
    assert!(!rows.join("\n").contains(KEY_ONE));
    assert!(!rows.join("\n").contains(KEY_TWO));
}

#[test]
fn wiring_public_login_registers_the_catalog_on_demand() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic().shared()])).0);
    shell.enter("/login opencode-free");
    let rows = panel_rows(&shell).join("\n");
    assert!(
        rows.contains("Select model") && rows.contains("OpenCode Free"),
        "{rows}"
    );
    assert!(
        matches!(shell.transcript.last(), Some(Entry::Notice(s)) if s == "Public requests may be refused")
    );
}

#[test]
fn registered_public_provider_opens_models_without_a_saved_account() {
    let public = Recording::new(
        "opencode-free",
        "OpenCode Free",
        &["sample"],
        Some("sample"),
    )
    .shared();
    let scratch = Scratch::new("connect-public");
    let (file, store) = scratch_store(&scratch);
    let mut chat = chat_over(&[], store);
    chat.register_public(public.clone());
    let (mut conversation, _) = talk(chat);
    conversation.use_sign_in_file(file.clone());
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login");
    assert!(panel_rows(&shell)
        .join(" ")
        .contains("OpenCode Free · Public catalog · 0 saved"));
    shell.key(Key::Enter);
    assert!(panel_rows(&shell).join(" ").contains("Select model"));
    assert!(
        matches!(shell.transcript.last(), Some(Entry::Notice(s)) if s == "Public requests may be refused")
    );
    assert!(!file.exists());
    assert!(public.requests().is_empty());
}

#[test]
fn methods_are_ordered_and_a_single_method_is_skipped() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let antigravity = Recording::new(
        "antigravity",
        "Antigravity",
        &["antigravity-default"],
        Some("antigravity-default"),
    )
    .shared();
    let scratch = Scratch::new("connect-methods");
    let mut boot = Boot::default();
    let (file, store) = scratch_store(&scratch);
    let (mut conversation, _) = talk(chat_over(&[anthropic, openai, antigravity], store));
    conversation.use_sign_in_file(file);
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login");

    // Anthropic: subscription first, API key last.
    shell.key(Key::Enter);
    let rows = panel_rows(&shell);
    assert!(
        rows.iter().any(|row| row == "  Sign in to Anthropic"),
        "{rows:#?}"
    );
    let subscription = rows
        .iter()
        .position(|row| row == "  ❯ Claude subscription")
        .expect("subscription first");
    let key = rows
        .iter()
        .position(|row| row == "    Anthropic API key")
        .expect("API key last");
    assert!(subscription < key, "{rows:#?}");

    // OpenAI: Codex subscription first, API key last.
    shell.key(Key::Esc);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let rows = panel_rows(&shell);
    assert!(
        rows.iter().any(|row| row == "  Sign in to OpenAI"),
        "{rows:#?}"
    );
    let subscription = rows
        .iter()
        .position(|row| row == "  ❯ Codex subscription")
        .expect("Codex subscription first");
    let key = rows
        .iter()
        .position(|row| row == "    OpenAI API key")
        .expect("OpenAI API key last");
    assert!(subscription < key, "{rows:#?}");

    // Antigravity has one path, so its method list is skipped for the label screen.
    shell.key(Key::Esc);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let rows = panel_rows(&shell);
    assert!(
        rows.iter().any(|row| row == "  Name this account"),
        "{rows:#?}"
    );
    assert!(
        !rows
            .iter()
            .any(|row| row.contains("Sign in to Antigravity")),
        "{rows:#?}"
    );
    assert!(
        !rows
            .iter()
            .any(|row| row.contains("Antigravity browser sign-in")),
        "{rows:#?}"
    );
    shell.key(Key::Esc);
    assert!(
        panel_rows(&shell)
            .iter()
            .any(|row| row == "  Select a provider:"),
        "Esc on the skipped label returns to the Provider list"
    );
}

#[test]
fn unavailable_method_shows_its_reason_and_no_fallback() {
    let mut panel = connect::Panel::open(
        vec![
            provider("anthropic", "Anthropic", connect::State::NotSignedIn, false),
            provider(
                "antigravity",
                "Antigravity",
                connect::State::NotSignedIn,
                false,
            ),
        ],
        "/login",
    );
    // Anthropic: the method menu lists both methods, and Enter on the unavailable subscription
    // shows its reason without opening the label or key screen.
    panel.key(Key::Enter);
    let rows = panel.rows(WIDTH, HEIGHT);
    assert!(rows.iter().any(|row| row == "  ❯ Claude subscription"));
    assert!(rows.iter().any(|row| row == "    Anthropic API key"));
    panel.key(Key::Enter);
    let rows = panel.rows(WIDTH, HEIGHT);
    assert!(
        rows.iter().any(|row| row.contains("OAuth is unavailable")),
        "{rows:#?}"
    );
    assert!(!rows.iter().any(|row| row.contains("Name this account")));
    assert!(!rows.iter().any(|row| row.contains("key for")));

    // Antigravity: its one method is unavailable, so the reason is shown and there is no key
    // fallback or label screen.
    panel.key(Key::Esc);
    panel.key(Key::Down);
    panel.key(Key::Enter);
    let rows = panel.rows(WIDTH, HEIGHT);
    assert!(
        rows.iter()
            .any(|row| row.contains("does not accept API keys") || row.contains("oauth method")),
        "{rows:#?}"
    );
    assert!(!rows.iter().any(|row| row.contains("Name this account")));
    assert!(!rows.iter().any(|row| row.contains("key for")));
}

#[test]
fn esc_goes_back_one_screen_at_each_level_and_saves_nothing() {
    let anthropic = anthropic().shared();
    let scratch = Scratch::new("connect-esc");
    let (file, store) = scratch_store(&scratch);
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(std::slice::from_ref(&anthropic), store));
    conversation.use_sign_in_file(file.clone());
    let mut shell = super::shell(&mut boot, conversation);
    shell.enter("/login");

    // Providers -> Methods -> Label -> Key.
    shell.key(Key::Enter);
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  Sign in to Anthropic"));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  Name this account"));
    for c in "work".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Enter);
    assert_eq!(panel_rows(&shell)[1], "  Anthropic key for work");

    // Key -> Label -> Methods -> Providers -> closed, one screen per Esc.
    shell.key(Key::Esc);
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  Name this account"));
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  ❯ Account label  work▏"));
    shell.key(Key::Esc);
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  Sign in to Anthropic"));
    shell.key(Key::Esc);
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  Select a provider:"));
    assert!(!shell.transcript.iter().any(|entry| matches!(
        entry,
        Entry::Submitted { result, .. } if result.iter().any(|line| line == "Login interrupted")
    )));
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Login interrupted"))
    );
    assert!(!shell.conversation.modal());
    assert!(!file.exists(), "Esc saves no credential");
    assert!(anthropic.logins().is_empty());

    // Browser wait is one more level: Esc cancels and returns to the label.
    let mut panel = connect::Panel::open(
        vec![provider(
            "anthropic",
            "Anthropic",
            connect::State::NotSignedIn,
            true,
        )],
        "/login",
    );
    panel.key(Key::Enter);
    panel.key(Key::Enter);
    for c in "work".chars() {
        panel.key(Key::Char(c));
    }
    assert!(matches!(panel.key(Key::Enter),
        connect::Action::StartBrowser { provider, label, auth: "oauth", line }
        if provider == "anthropic" && label == "work" && line == "/login"));
    let rows = panel.rows(WIDTH, HEIGHT);
    assert!(rows
        .iter()
        .any(|row| row == "  Finish sign-in in your browser"));
    assert!(
        rows.iter()
            .any(|row| row == "  Claude subscription · work · Waiting for approval"),
        "{rows:#?}"
    );
    assert!(matches!(
        panel.key(Key::Esc),
        connect::Action::CancelBrowser
    ));
    let rows = panel.rows(WIDTH, HEIGHT);
    assert!(rows.iter().any(|row| row == "  Name this account"));
    assert!(rows.iter().any(|row| row == "  ❯ Account label  work▏"));
}

#[test]
fn browser_wait_ignores_input_until_the_address_arrives() {
    let (mut panel, worker) = waiting("anthropic");
    panel.key(Key::Char('c'));
    panel.paste("early");
    panel.key(Key::Enter);
    assert!(worker.answers.try_recv().is_err());
    panel.key(Key::Char('c'));
    panel.paste("early");
    show_address(&mut panel, &worker);
    panel.paste("code#private-state");
    panel.key(Key::Enter);
    assert_eq!(worker.answers.try_recv().unwrap(), "code#private-state");
}

fn waiting(id: &str) -> (connect::Panel, Interactive) {
    let mut panel = connect::Panel::open(
        vec![provider(id, id, connect::State::NotSignedIn, true)],
        "/connect",
    );
    panel.key(Key::Enter);
    if id != "antigravity" {
        panel.key(Key::Enter);
    }
    panel.paste("work");
    assert!(matches!(
        panel.key(Key::Enter),
        connect::Action::StartBrowser { .. }
    ));
    let worker = panel.start_browser().unwrap();
    (panel, worker)
}

fn show_address(panel: &mut connect::Panel, worker: &Interactive) {
    worker
        .updates
        .send(SignInUpdate::Address("https://example.invalid/".into()))
        .unwrap();
    assert!(panel.poll());
}

/// Exercise the same copy adapter the panel uses, without touching the user's clipboard.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn copy_sign_in_address_sends_the_complete_url_to_the_clipboard() {
    const ADDRESS: &str = "https://example.invalid/authorize?scope=a%20b&state=synthetic-state";
    const CHILD: &str = "RYUZI_TEST_CONNECT_COPY";
    if std::env::var_os(CHILD).is_none() {
        let scratch = Scratch::new("connect-copy");
        let log = scratch.0.join("clipboard.json");
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("CLIPBOARD_STAND_IN_LOG", &log)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "copying the sign-in address failed"
        );
        for bytes in [&output.stdout, &output.stderr] {
            assert!(!String::from_utf8_lossy(bytes).contains("synthetic-state"));
        }
        let entry: Value = serde_json::from_slice(&std::fs::read(log).unwrap()).unwrap();
        assert_eq!(entry["stdin"], ADDRESS);
        return;
    }
    let (mut panel, worker) = waiting("openai");
    worker
        .updates
        .send(SignInUpdate::Address(ADDRESS.into()))
        .unwrap();
    assert!(panel.poll());
    panel.key(Key::Char('c'));
    assert!(panel
        .rows(WIDTH, HEIGHT)
        .join("")
        .contains("Address copied."));
    assert!(worker.answers.try_recv().is_err());
}

#[test]
fn oversized_browser_input_is_discarded_with_the_provider_message() {
    for id in ["anthropic", "openai", "antigravity"] {
        let (mut panel, worker) = waiting(id);
        show_address(&mut panel, &worker);
        let limit = "x".repeat(32 * 1024);
        let reason = if id == "anthropic" {
            "Expected code#state from this sign-in."
        } else {
            "That is not the address the sign-in page sent the browser to."
        };
        panel.paste(&format!("{limit}x"));
        assert!(panel.rows(WIDTH, HEIGHT).join("").contains(reason));
        panel.key(Key::Enter);
        assert!(worker.answers.try_recv().is_err());
        panel.paste(&limit);
        panel.key(Key::Enter);
        assert_eq!(worker.answers.try_recv().unwrap(), limit);
        panel.paste(&limit[1..]);
        panel.key(Key::Char('é'));
        assert!(panel.rows(WIDTH, HEIGHT).join("").contains(reason));
        panel.key(Key::Enter);
        assert!(worker.answers.try_recv().is_err());
    }
}

#[test]
fn browser_paste_drops_controls_before_display_and_submission() {
    let (mut panel, worker) = waiting("anthropic");
    show_address(&mut panel, &worker);
    panel.paste("ab\tc\u{1b}#s\u{85}\r\n");
    assert!(panel
        .rows(WIDTH, HEIGHT)
        .iter()
        .any(|row| row.ends_with("prompted > •••••")));
    panel.key(Key::Enter);
    assert_eq!(worker.answers.try_recv().unwrap(), "abc#s");
}

#[test]
fn browser_scroll_moves_down_immediately_after_reaching_the_top() {
    let (mut panel, worker) = waiting("openai");
    show_address(&mut panel, &worker);
    let all = panel.rows(WIDTH, HEIGHT);
    panel.rows(WIDTH, 3);
    for _ in 0..100 {
        panel.key(Key::Up);
    }
    assert_eq!(panel.rows(WIDTH, 3), all[..3]);
    panel.key(Key::Down);
    assert_eq!(panel.rows(WIDTH, 3), all[1..4]);
    panel.rows(WIDTH, HEIGHT);
    assert_eq!(panel.rows(WIDTH, 3), all[all.len() - 3..]);
}

#[test]
fn browser_addresses_wrap_exactly_and_answers_stay_in_the_panel() {
    for id in ["anthropic", "openai", "antigravity"] {
        let mut boot = Boot::default();
        let provider = Recording::new(id, id, &["model"], Some("model")).shared();
        let scratch = Scratch::new(&format!("connect-browser-{id}"));
        let (file, store) = scratch_store(&scratch);
        let mut shell = shell(&mut boot, talk(chat_over(&[provider], store)).0);
        shell.conversation.use_sign_in_file(file);
        let (opened, browser) = std::sync::mpsc::channel();
        shell.conversation.sign_in_browser = Some((opened, None));
        let journal = WaitingJournal::default();
        let records = journal.records.clone();
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
        shell.enter("/connect");
        shell.key(Key::Enter);
        if id != "antigravity" {
            shell.key(Key::Enter);
        }
        shell.enter("work");
        let mut address = browser.recv_timeout(Duration::from_secs(5)).unwrap();
        if id == "anthropic" {
            let start = address.find("http%3A%2F%2Flocalhost%3A").unwrap();
            let end = address.find("%2Fcallback&").unwrap() + "%2Fcallback".len();
            address.replace_range(
                start..end,
                "https%3A%2F%2Fplatform.claude.com%2Foauth%2Fcode%2Fcallback",
            );
        }
        shell.tick(Instant::now());
        for width in [47, 80, WIDTH] {
            let rows = shell.screen_at(width, HEIGHT);
            let start = rows
                .iter()
                .position(|row| row.starts_with("https://"))
                .unwrap();
            let end = rows
                .iter()
                .position(|row| row.contains("Paste code here if prompted >"))
                .unwrap();
            assert_eq!(rows[start..end].concat(), address);
            assert!(rows[..start]
                .concat()
                .contains("Browser didn't open? Use the address below to sign in (c to copy)"));
        }
        // The address wraps at the screen's edge, and a click on it opens it whole.
        let opened = reply_links::opened_on_rows(&mut shell, "https://");
        assert_eq!(opened, [[address]]);
        let secret = "code-never-recorded#stale";
        shell.input(Input::Paste(secret.into()), Instant::now(), WIDTH, HEIGHT);
        let screen = shell.screen().join("\n");
        assert!(screen.contains(&format!(
            "Paste code here if prompted > {}",
            "•".repeat(secret.len())
        )));
        assert!(!screen.contains(secret));
        shell.key(Key::Enter);
        let reason = if id == "anthropic" {
            "Expected code#state from this sign-in."
        } else {
            "That is not the address the sign-in page sent the browser to."
        };
        shell.wait(|shell| {
            shell
                .screen()
                .join("\n")
                .contains(&format!("prompted >\n  {reason}"))
        });
        shell.input(Input::Paste(secret.into()), Instant::now(), WIDTH, HEIGHT);
        shell.key(Key::Esc);
        assert!(shell.screen().join("").contains("Name this account"));
        assert!(!shell.conversation.busy());
        let recorded = format!("{:?} {:?}", shell.transcript, records.lock().unwrap());
        for private in ["code-never-recorded", "private-state"] {
            assert!(!recorded.contains(private));
            assert!(!shell.screen().join("").contains(private));
        }
        assert!(shell.composer.draft().is_empty());
    }
}

#[test]
fn key_sign_in_from_the_panel_is_in_use_with_its_result_line() {
    let anthropic = anthropic().shared();
    let scratch = Scratch::new("connect-key-sign-in");
    let (file, store) = scratch_store(&scratch);
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(std::slice::from_ref(&anthropic), store));
    conversation.use_sign_in_file(file.clone());
    let mut shell = super::shell(&mut boot, conversation);
    shell.enter("/login");
    shell.key(Key::Enter);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    for c in "work".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Enter);
    assert_eq!(panel_rows(&shell)[1], "  Anthropic key for work");

    let effects = shell.input(Input::Paste(KEY_ONE.into()), Instant::now(), WIDTH, HEIGHT);
    assert!(panel_rows(&shell)[3].contains('•'));
    assert_no_key(&shell, &effects, KEY_ONE);
    let effects = {
        let mut all = effects;
        all.extend(shell.key(Key::Enter));
        all
    };
    assert_eq!(
        shell.transcript.last(),
        Some(&Entry::Submitted {
            line: "/login".into(),
            result: vec!["Saved anthropic account work. Using it for this Session.".into()],
        })
    );
    assert!(panel_rows(&shell).join(" ").contains("Select model"));
    shell.key(Key::Esc);
    assert_no_key(&shell, &effects, KEY_ONE);
    let store = Protected::at(Some(file.clone()), Scrambling);
    let accounts = store.accounts("anthropic").unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].label, "work");
    assert!(accounts[0].default);
    assert_eq!(anthropic.logins(), [KEY_ONE], "item 1 activation ran once");
    shell.prompt("Hello.");
    assert_eq!(
        anthropic.keys(),
        [KEY_ONE],
        "the next prompt uses the new account"
    );
}

#[test]
fn saved_provider_opens_accounts_and_esc_restores_provider_focus() {
    let openai = openai().shared();
    let scratch = Scratch::new("connect-accounts");
    let (file, store) = scratch_store(&scratch);
    add_account(&file, "openai", "work", KEY_ONE);
    add_account(&file, "openai", "personal", KEY_TWO);
    let before = std::fs::read(&file).unwrap();
    let mut boot = Boot::default();
    let mut chat = chat_over(&[anthropic().shared(), openai.clone()], store);
    chat.login("openai").unwrap();
    let (mut conversation, _) = talk(chat);
    conversation.use_sign_in_file(file.clone());
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let rows = panel_rows(&shell);
    assert_eq!(
        &rows[3..],
        [
            "  OpenAI accounts",
            "  ❯ 1. work · API key · ✔ In use here · User default",
            "    2. personal · API key",
            "    3. When an account reaches its limit › Off",
            "    4. Add account",
            "  ↑/↓ to move · Enter to use and set default · s to use this Session only",
            "  n to rename · d to remove · c to check connection · Esc to go back",
        ]
    );
    assert_no_key(&shell, &[], KEY_ONE);
    assert_no_key(&shell, &[], KEY_TWO);
    shell.key(Key::Esc);
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  ❯ 2. OpenAI · work · API key · 2 saved"));
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert_eq!(openai.logins().len(), 1);
    assert!(openai.requests().is_empty());
}

#[test]
fn add_account_can_back_out_or_activate_a_second_key_without_changing_default() {
    let openai = openai().shared();
    let scratch = Scratch::new("connect-add");
    let (file, store) = scratch_store(&scratch);
    add_account(&file, "openai", "home", KEY_ONE);
    let before = std::fs::read(&file).unwrap();
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(std::slice::from_ref(&openai), store));
    conversation.use_sign_in_file(file.clone());
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login");
    shell.key(Key::Enter);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    assert_eq!(panel_rows(&shell)[1], "  Sign in to OpenAI");
    shell.key(Key::Char('2'));
    shell.enter("home");
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  Account already exists. Choose another label."));
    for _ in 0..4 {
        shell.key(Key::Backspace);
    }
    shell.enter("work");
    let mut effects = Vec::new();
    for c in KEY_TWO.chars() {
        effects.extend(shell.key(Key::Char(c)));
    }
    assert_no_key(&shell, &effects, KEY_TWO);
    shell.key(Key::Esc);
    shell.key(Key::Enter);
    assert!(!panel_rows(&shell).join("").contains('•'));
    for _ in 0..3 {
        shell.key(Key::Esc);
    }
    assert!(panel_rows(&shell)
        .iter()
        .any(|row| row == "  ❯ 3. Add account"));
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert!(openai.logins().is_empty());
    shell.key(Key::Enter);
    shell.key(Key::Char('2'));
    shell.enter("work");
    shell.input(Input::Paste(KEY_TWO.into()), Instant::now(), WIDTH, HEIGHT);
    assert!(openai.logins().is_empty());
    shell.key(Key::Enter);
    assert_no_key(&shell, &[], KEY_TWO);
    assert_eq!(openai.logins(), [KEY_TWO]);
    assert!(openai.requests().is_empty());
    shell.key(Key::Esc);
    shell.enter("/login");
    assert!(panel_rows(&shell)
        .join("")
        .contains("OpenAI · work · API key · 2 saved"));
    shell.key(Key::Enter);
    let rows = panel_rows(&shell);
    assert_eq!(rows[4], "  ❯ 1. home · API key · User default");
    assert_eq!(rows[5], "    2. work · API key · ✔ In use here");
}

#[test]
fn add_with_one_method_returns_directly_to_accounts() {
    let provider = Recording::new("local", "Local", &["sample"], Some("sample")).shared();
    let scratch = Scratch::new("connect-add-one");
    let (file, store) = scratch_store(&scratch);
    add_account(&file, "local", "home", KEY_ONE);
    let before = std::fs::read(&file).unwrap();
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(&[provider], store));
    conversation.use_sign_in_file(file.clone());
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login");
    shell.key(Key::Enter);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    assert_eq!(panel_rows(&shell)[1], "  Name this account");
    shell.key(Key::Esc);
    assert_eq!(panel_rows(&shell)[3], "  Local accounts");
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

/// fixtures/access/login-menu-cancel-120x40.json replayed against the new first screen.
///
/// Compared with the recording: the overline on row 28, the title `Login` on row 29, the
/// selection marker and number prefix of each option row (35-37) and the focus after every
/// recorded Up/Down step, the hint `Esc to cancel` on row 39, and `Login interrupted` in the
/// transcript with the composer restored (echo on row 6, result on row 7, composer row 37)
/// after Esc.
/// Ryuzi's own: the Provider names and states in rows 35-37, the explanatory text on row 31 and
/// `Select a provider:` on row 33, which replace the comparator's account-type copy. Nothing is
/// saved or sent.
#[test]
fn login_menu_cancel_fixture_replays_against_the_new_first_screen() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read("../../tests/fixtures/access/login-menu-cancel-120x40.json").unwrap(),
    )
    .unwrap();
    let steps = fixture["steps"].as_array().unwrap();
    let menu_rows = &steps[2]["rows"];
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    // Two private Providers plus public access give the recorded three-row wrap.
    let scratch = Scratch::new("connect-login-menu-cancel");
    let (file, store) = scratch_store(&scratch);
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(&[anthropic.clone(), openai.clone()], store));
    conversation.use_sign_in_file(file.clone());
    let mut shell = super::shell(&mut boot, conversation);
    shell.enter("/login");

    let overline = menu_rows["28"]
        .as_str()
        .unwrap()
        .replace("{overlineFullWidth}", &"▔".repeat(WIDTH));
    let names = ["Anthropic", "OpenAI", "OpenCode Free"];
    let focus_rows = |shell: &Shell, focus: usize| {
        let screen = shell.screen();
        assert_eq!(screen[28], overline, "recorded overline");
        assert_eq!(
            screen[29],
            menu_rows["29"].as_str().unwrap(),
            "recorded title"
        );
        assert_eq!(
            screen[39],
            menu_rows["39"].as_str().unwrap(),
            "recorded hint"
        );
        for (index, name) in names.iter().enumerate() {
            let row = &screen[35 + index];
            let prefix = if index + 1 == focus {
                format!("  ❯ {}. ", index + 1)
            } else {
                format!("    {}. ", index + 1)
            };
            assert!(row.starts_with(&prefix), "row {}: {row:?}", 35 + index);
            assert!(row.contains(name), "Ryuzi Provider row {row:?}");
        }
    };
    focus_rows(&shell, 1);
    for step in &steps[3..9] {
        for key in step["input"]["keys"].as_array().unwrap() {
            let key = match key.as_str().unwrap() {
                "Down" => Key::Down,
                "Up" => Key::Up,
                other => panic!("unexpected key {other}"),
            };
            shell.key(key);
        }
        focus_rows(&shell, step["focus"].as_u64().unwrap() as usize);
    }
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Login interrupted"))
    );
    assert!(!shell.conversation.modal());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ /login");
    assert_eq!(screen[7], "  ⎿ \u{a0}Login interrupted");
    assert_eq!(screen[37], "❯\u{a0}");
    assert_eq!(screen[36], rule());
    assert_eq!(screen[38], rule());
    assert!(!file.exists());
    assert!(anthropic.logins().is_empty());
    assert!(openai.logins().is_empty());
    assert!(anthropic.requests().is_empty());
    assert!(openai.requests().is_empty());
}

fn rule() -> String {
    "─".repeat(WIDTH)
}
