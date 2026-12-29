use super::*;
use crate::adapters::output::credentials::{tests::Scrambling, FILE};
use crate::adapters::output::profile::tests::Scratch;
use crate::application::chat::{Catalog, CredentialStore, Provider, Request};
use crate::domain::turn::{Event, Reply};

#[derive(Default)]
struct Script {
    connections: Mutex<Vec<String>>,
    requests: Mutex<Vec<String>>,
}

impl Provider for Script {
    fn id(&self) -> &str {
        "openai"
    }

    fn name(&self) -> &str {
        "OpenAI"
    }

    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.connections.lock().unwrap().push(
            key.account_id
                .clone()
                .unwrap_or_else(|| "environment".into()),
        );
        if key.secret().starts_with("refused") {
            return Err(format!("Access denied for {}", key.secret()));
        }
        Ok(Catalog {
            models: None,
            default: Some("sample".into()),
        })
    }

    fn stream(
        &self,
        _: &Request,
        key: &Credential,
        _: &mut dyn FnMut(Delta),
        _: &mut dyn FnMut(Event),
        _: &Interrupt,
    ) -> Result<Reply, TurnError> {
        self.requests
            .lock()
            .unwrap()
            .push(key.account_id.clone().unwrap());
        Err(TurnError::Cut)
    }
}

fn session(name: &str) -> (Scratch, Arc<Script>, Conversation) {
    let scratch = Scratch::new(name);
    let file = scratch.0.join(FILE);
    let provider = Arc::new(Script::default());
    let store = Protected::at(Some(file.clone()), Scrambling);
    let chat = Chat::new(vec![provider.clone()], Box::new(store));
    let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
    view.sign_in_file = Some(file);
    (scratch, provider, view)
}

fn press(view: &mut Conversation, key: Key, log: &mut Entries) {
    view.drawn();
    view.key(
        key,
        Instant::now(),
        (120, 40),
        log,
        &mut Default::default(),
        &mut Default::default(),
    );
}

fn key_login(view: &mut Conversation, input: &str) -> Entries {
    let mut log = Entries::default();
    view.login("openai work", "/login openai work".into(), &mut log);
    view.paste(input);
    let rows = view.panel(120).unwrap();
    assert_eq!(rows[5], format!("  ❯ {}", "•".repeat(input.len())));
    assert!(!rows.join(" ").contains(input));
    press(view, Key::Enter, &mut log);
    log
}

fn browser(view: &mut Conversation) {
    let sign_in = Operation::start("/connect".into(), "Waiting".into(), |_| {
        let grant = serde_json::json!({"plan_provider":"openai","access_token":"synthetic"});
        let key = Credential::oauth(grant, None).unwrap();
        Ok(("openai".into(), "work".into(), key, None))
    });
    // What it came to is sent before its thread ends.
    let until = Instant::now() + Duration::from_secs(5);
    while !sign_in.worker.is_finished() {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    view.sign_in = Some(sign_in);
}

fn receipt(log: &[Entry]) -> &str {
    let [Entry::Submitted { result, .. }] = log else {
        panic!("expected one result")
    };
    assert_eq!(result.len(), 1);
    &result[0]
}

const SAVED: &str = "Saved openai account work. Using it for this Session.";

fn send(view: &mut Conversation) {
    let outgoing = view.chat.submit("Next").unwrap();
    assert!(matches!(
        outgoing.run(&mut |_| {}, &Interrupt::default()),
        Err(TurnError::Cut)
    ));
}

fn check_activation(plan: bool) {
    let (_scratch, provider, mut view) = session(if plan { "browser-login" } else { "key-login" });
    let log = if plan {
        browser(&mut view);
        let mut log = Entries::default();
        view.poll_sign_in(&mut log);
        view.poll_sign_in(&mut log);
        log
    } else {
        key_login(&mut view, "synthetic")
    };
    assert_eq!(receipt(&log), SAVED);
    let store = view.sign_in_store();
    let accounts = store.accounts("openai").unwrap();
    assert_eq!(accounts.len(), 1);
    assert!(accounts[0].default);
    assert_eq!(store.named("openai", "work").unwrap().is_plan(), plan);
    let id = &accounts[0].id;
    assert_eq!(
        *provider.connections.lock().unwrap(),
        std::slice::from_ref(id)
    );
    send(&mut view);
    assert_eq!(*provider.requests.lock().unwrap(), std::slice::from_ref(id));
}

#[test]
fn masked_key_activates_once() {
    check_activation(false);
}

#[test]
fn browser_activates_once() {
    check_activation(true);
}

#[test]
fn escape_before_address_or_during_exchange_closes_the_listener_without_saving() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};

    for exchange in [false, true] {
        let (_scratch, provider, mut view) = session(&format!("escape-exchange-{exchange}"));
        let tokens = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let (opened, browser) = mpsc::channel();
        let port = exchange.then(|| tokens.local_addr().unwrap().port());
        view.sign_in_browser = Some((opened, port));
        let mut log = Entries::default();
        view.login("openai", "/connect".into(), &mut log);
        press(&mut view, Key::Enter, &mut log);
        view.paste("work");
        press(&mut view, Key::Enter, &mut log);
        let stop = view.sign_in.as_ref().unwrap().interrupt.clone();
        let timeout = Duration::from_secs(5);
        let address = browser.recv_timeout(timeout).unwrap();
        let fields: std::collections::HashMap<_, _> =
            form_urlencoded::parse(address.split_once('?').unwrap().1.as_bytes()).collect();
        let redirect = &fields["redirect_uri"];
        let callback = url::Url::parse(redirect).unwrap().port().unwrap();
        let socket = ([127, 0, 0, 1], callback).into();
        // The address is queued but has not reached the waiting screen yet.
        assert!(!view.panel(120).unwrap().join("").contains("https://"));
        if exchange {
            view.poll(Instant::now(), &mut log, &mut Default::default(), false);
            view.paste(&format!("{redirect}?code=winner&state={}", fields["state"]));
            press(&mut view, Key::Enter, &mut log);
            let (send, pending) = mpsc::channel();
            thread::spawn(move || send.send(tokens.accept()).unwrap());
            let (stream, _) = pending.recv_timeout(timeout).unwrap().unwrap();
            stream.set_read_timeout(Some(timeout)).unwrap();
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
            }
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .unwrap();
            let mut body = vec![0; length.parse().unwrap()];
            reader.read_exact(&mut body).unwrap();
            assert!(String::from_utf8(body).unwrap().contains("code=winner"));
            press(&mut view, Key::Esc, &mut log);
            // A successful reply can race the cancellation closing the connection.
            let reply = r#"{"access_token":"late","refresh_token":"refresh","token_type":"Bearer","expires_in":3600}"#;
            let _ = write!(
                reader.get_mut(),
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        } else {
            press(&mut view, Key::Esc, &mut log);
        }
        assert!(stop.is_set());
        view.interrupted.pop().unwrap().join().unwrap();
        assert!(TcpStream::connect_timeout(&socket, Duration::from_millis(200)).is_err());
        view.poll_sign_in(&mut log);
        assert!(log.is_empty());
        assert!(view
            .panel(120)
            .unwrap()
            .join("")
            .contains("Name this account"));
        assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
        assert!(provider.connections.lock().unwrap().is_empty());
    }
}

#[test]
fn pending_escape_cancels_a_queued_panel_login_before_it_can_save() {
    let (_scratch, provider, mut view) = session("cancel-connect-browser");
    let mut panel = connect::Panel::open(view.connect_providers(), "/login");
    panel.key(Key::Enter);
    panel.key(Key::Enter);
    panel.paste("work");
    assert!(matches!(
        panel.key(Key::Enter),
        connect::Action::StartBrowser { .. }
    ));
    let worker = panel.start_browser().unwrap();
    worker
        .updates
        .send(enrollment::SignInUpdate::Address(
            "https://example.invalid/".into(),
        ))
        .unwrap();
    panel.poll();
    panel.key(Key::Enter);
    assert!(worker.answers.try_recv().is_err());
    view.panel = Some(Panel::Connect(panel));
    view.paste("pending-secret");
    assert!(view.panel(120).unwrap().join("").contains('•'));
    browser(&mut view);
    let mut log = Entries::default();
    view.poll(Instant::now(), &mut log, &mut Default::default(), true);
    press(&mut view, Key::Esc, &mut log);
    view.poll_sign_in(&mut log);
    assert!(log.is_empty());
    assert!(view
        .panel(120)
        .unwrap()
        .iter()
        .any(|r| r == "  ❯ Account label  work▏"));
    assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
    assert!(provider.connections.lock().unwrap().is_empty());
    assert!(provider.requests.lock().unwrap().is_empty());
}

#[test]
fn cancelled_browser_discards_even_a_queued_success() {
    let (_scratch, provider, mut view) = session("cancel-browser");
    view.start_operation("/compact".into(), "Compacting".into(), |stop| {
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(1));
        }
        Err("Stopped".into())
    });
    browser(&mut view);
    let mut log = Entries::default();
    assert_eq!(view.spinner(Instant::now()).as_deref(), Some("Waiting"));
    assert!(view.withdraw_sign_in(&mut log));
    view.poll_sign_in(&mut log);
    assert_eq!(receipt(&log), "Operation cancelled.");
    // What the conversation does beside it goes on, until it is stopped itself.
    assert_eq!(view.spinner(Instant::now()).as_deref(), Some("Compacting"));
    assert!(!view.withdraw_sign_in(&mut log));
    view.withdraw(&mut log);
    assert!(!view.busy() && log.len() == 2);
    assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
    assert!(provider.connections.lock().unwrap().is_empty());
    log.clear();
    browser(&mut view);
    view.poll_sign_in(&mut log);
    assert_eq!(receipt(&log), SAVED);
    assert_eq!(provider.connections.lock().unwrap().len(), 1);
}

#[test]
fn sign_in_keeps_a_usable_model_on_another_provider() {
    use crate::adapters::output::recording::Recording;

    let (_scratch, provider, mut view) = session("sign-in-other-model");
    let other = Recording::new("opencode-free", "Public", &["other"], Some("other")).shared();
    view.chat.register_public(other.clone());
    let mut log = Entries::default();
    view.login("openai work", "/connect".into(), &mut log);
    view.paste("synthetic");
    press(&mut view, Key::Enter, &mut log);
    assert_eq!(receipt(&log), SAVED);
    assert_eq!(provider.connections.lock().unwrap().len(), 1);
    let outgoing = view.chat.submit("Next").unwrap();
    assert_eq!(outgoing.recipient(), "opencode-free");
    outgoing.run(&mut |_| {}, &Interrupt::default()).unwrap();
    assert!(provider.requests.lock().unwrap().is_empty());
    assert_eq!(other.requests().len(), 1);
}

fn previous(view: &mut Conversation) -> String {
    let mut store = view.sign_in_store();
    store
        .change(
            "openai",
            Change::Add("home", &Credential::api_key("previous"), false),
        )
        .unwrap();
    view.chat.login("openai").unwrap();
    store.named("openai", "home").unwrap().account_id.unwrap()
}

#[test]
fn default_is_assigned_only_if_missing_on_reopen() {
    for remove in [false, true] {
        let (_scratch, provider, mut view) = session("sign-in-default");
        let home = previous(&mut view);
        if remove {
            let mut store = view.sign_in_store();
            store
                .change(
                    "openai",
                    Change::Add("other", &Credential::api_key("another"), false),
                )
                .unwrap();
            store.change("openai", Change::Delete("home")).unwrap();
        }
        assert_eq!(receipt(&key_login(&mut view, "synthetic")), SAVED);
        let store = view.sign_in_store();
        let work = store.named("openai", "work").unwrap().account_id.unwrap();
        send(&mut view);
        assert_eq!(
            *provider.requests.lock().unwrap(),
            std::slice::from_ref(&work)
        );
        let default = store.load("openai").unwrap().unwrap();
        assert_eq!(default.account_id, Some(if remove { work } else { home }));
    }
}

#[test]
fn failed_activation_keeps_the_route_and_redacts_the_reason() {
    let (_scratch, provider, mut view) = session("sign-in-failure");
    let home = previous(&mut view);
    let log = key_login(&mut view, "refused");
    assert_eq!(receipt(&log), "Saved openai account work. Activation failed: Access denied for <token>. Account not in use.");
    assert!(view.sign_in_store().named("openai", "work").is_ok());
    send(&mut view);
    assert_eq!(*provider.requests.lock().unwrap(), [home]);
}

mod account_actions {
    use super::*;

    fn pair(name: &str) -> (Scratch, Arc<Script>, Conversation) {
        let (scratch, provider, mut view) = session(name);
        previous(&mut view);
        let grant = serde_json::json!({"plan_provider":"openai","access_token":"synthetic"});
        let plan = Credential::oauth(grant, None).unwrap();
        view.sign_in_store()
            .change("openai", Change::Add("work", &plan, false))
            .unwrap();
        (scratch, provider, view)
    }

    fn open(view: &mut Conversation) {
        let mut log = Entries::default();
        view.login("openai", "/login openai".into(), &mut log);
        assert!(log.is_empty() && view.panel(120).is_some());
    }

    fn keys(view: &mut Conversation, keys: &[Key]) {
        for &key in keys {
            press(view, key, &mut Entries::default());
        }
    }

    fn rows(view: &Conversation) -> String {
        view.panel(120).unwrap().join("\n")
    }

    fn go_accounts(name: &str) -> (Scratch, Conversation) {
        use crate::adapters::output::recording::Recording;

        let scratch = Scratch::new(name);
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        for (label, secret) in [("home", "test-go-key-home"), ("work", "test-go-key-work")] {
            store
                .change(
                    "opencode-go",
                    Change::Add(label, &Credential::api_key(secret), false),
                )
                .unwrap();
        }
        let work = store.named("opencode-go", "work").unwrap();
        let go = Recording::new("opencode-go", "OpenCode Go", &["sample"], Some("sample")).shared();
        let mut chat = Chat::new(vec![go], Box::new(store));
        chat.login("opencode-go").unwrap();
        chat.select_account("opencode-go", "work", work).unwrap();
        chat.restore(vec![Message::User("Earlier".into())]);
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        view.use_sign_in_file(file);
        (scratch, view)
    }

    /// The accounts of one Provider have one more row, for the user's switch: Off at first, saved in
    /// the user's settings alone, for this Provider alone (ADR 0101).
    #[test]
    fn the_switch_at_a_limit_is_a_row_of_the_providers_accounts() {
        let (scratch, _, mut view) = pair("limit-switch");
        let settings = || {
            let file = scratch.0.join("settings.json");
            std::fs::read(file).map_or(serde_json::Value::Null, |text| {
                serde_json::from_slice(&text).unwrap()
            })
        };
        open(&mut view);
        let off = "    3. When an account reaches its limit › Off\n    4. Add account";
        assert!(rows(&view).contains(off), "{}", rows(&view));
        assert!(!rows(&view).contains("sub-agents"));
        assert_eq!(settings(), serde_json::Value::Null);
        keys(&mut view, &[Key::Down, Key::Down]);
        for said in [
            "  ❯ 3. When an account reaches its limit › Off",
            "On: this conversation, and the sub-agents' own, go on with the other saved OpenAI \
             accounts, one after the other, and wait when all are used up. An API key is billed by \
             use and is passed over.",
            "Enter to switch",
        ] {
            let shown = rows(&view).replace("\n  wait", " wait");
            assert!(shown.contains(said), "{said}: {shown}");
        }
        // The keys of an account do nothing here.
        keys(&mut view, &[Key::Char('d'), Key::Char('s'), Key::Enter]);
        assert!(rows(&view).contains("❯ 3. When an account reaches its limit › On"));
        let on = serde_json::json!({"switchAccountAtLimit": {"openai": true}});
        assert_eq!(settings(), on);
        assert!(view.sign_in_store().switches("openai"));
        assert!(!view.sign_in_store().switches("anthropic"));
        keys(&mut view, &[Key::Esc, Key::Esc]);
        open(&mut view);
        assert!(rows(&view).contains("3. When an account reaches its limit › On"));
        keys(&mut view, &[Key::Down, Key::Down, Key::Enter]);
        assert!(rows(&view).contains("❯ 3. When an account reaches its limit › Off"));
        assert_eq!(settings(), serde_json::json!({}));
        for width in [60, 80] {
            let shown = view.panel(width).unwrap();
            assert!(
                shown.iter().all(|row| row.chars().count() <= width),
                "{shown:?}"
            );
        }
    }

    #[test]
    fn go_device_account_precedes_personal_key() {
        let (_scratch, mut view) = go_accounts("go-device-methods");
        view.login(
            "opencode-go",
            "/login opencode-go".into(),
            &mut Entries::default(),
        );
        keys(&mut view, &[Key::Up, Key::Enter]);
        let methods = rows(&view);
        assert!(
            methods.contains("❯ OpenCode account\n    OpenCode Go API key"),
            "{methods}"
        );
    }

    #[test]
    fn go_device_warns_once_on_activation_even_without_a_prompt() {
        for disabled in [false, true] {
            let (_scratch, mut view) = go_accounts("go-activation");
            view.effort =
                Effort::from_settings(&serde_json::json!({"skipOpenCodeGoUsageWarning": disabled}));
            let mut log = Entries::default();
            view.poll(Instant::now(), &mut log, &mut Default::default(), false);
            assert!(log.is_empty());
            let key = Credential::oauth(
                serde_json::json!({
                    "plan_provider":"opencode-go","access_token":"test-go-access"
                }),
                Some("saved".into()),
            )
            .unwrap();
            for _ in 0..2 {
                view.chat
                    .select_account("opencode-go", "device", key.clone())
                    .unwrap();
                view.poll(Instant::now(), &mut log, &mut Default::default(), false);
            }
            assert_eq!(log.len(), usize::from(!disabled));
            if !disabled {
                assert!(
                    matches!(&log[0], Entry::Notice(text) if text.contains("Extra Usage") && text.contains("restrict"))
                );
            }
            log.clear();
            view.reset_session();
            view.poll(Instant::now(), &mut log, &mut Default::default(), false);
            assert_eq!(log.len(), usize::from(!disabled), "new Session");
        }
    }

    #[test]
    fn go_device_escape_during_poll_leaves_saved_accounts_intact() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;

        let (scratch, mut view) = go_accounts("go-device-cancel");
        let file = scratch.0.join(FILE);
        let before = std::fs::read(&file).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        view.effort
            .go_loopback(listener.local_addr().unwrap().port());
        let mut log = Entries::default();
        view.login("opencode-go", "/connect".into(), &mut log);
        keys(&mut view, &[Key::Up, Key::Enter, Key::Enter]);
        view.paste("third");
        press(&mut view, Key::Enter, &mut log);
        assert!(rows(&view).contains("Waiting for approval"));
        let (send, requests) = mpsc::channel();
        let worker = thread::spawn(move || {
            for path in ["code", "token"] {
                let (socket, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                }
                assert!(head.starts_with(&format!("POST /console/auth/device/{path} ")));
                let size = head
                    .lines()
                    .find_map(|s| s.strip_prefix("Content-Length: "))
                    .unwrap();
                reader
                    .read_exact(&mut vec![0; size.parse().unwrap()])
                    .unwrap();
                send.send(reader.into_inner()).unwrap();
            }
            listener
        });
        let receive = || requests.recv_timeout(Duration::from_secs(10)).unwrap();
        let mut code = receive();
        let body = r#"{"device_code":"test-private","user_code":"TEST-PENDING","verification_uri_complete":"activate","expires_in":60,"interval":1}"#;
        write!(
            code,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        drop(code);
        let mut poll = receive();
        view.poll(Instant::now(), &mut log, &mut Default::default(), false);
        assert!(rows(&view).contains("TEST-PENDING"));
        assert!(!rows(&view).contains("test-private"));
        press(&mut view, Key::Esc, &mut log);
        let late =
            r#"{"access_token":"test-access","refresh_token":"test-refresh","expires_in":3600}"#;
        let _ = write!(
            poll,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{late}",
            late.len()
        );
        drop(poll);
        view.interrupted.pop().unwrap().join().unwrap();
        view.poll_sign_in(&mut log);
        let listener = worker.join().unwrap();
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        assert!(rows(&view).contains("Name this account") && !rows(&view).contains("TEST-PENDING"));
        assert!(log.is_empty());
        assert_eq!(std::fs::read(file).unwrap(), before);
        assert_eq!(view.chat.selected_label("opencode-go"), Some("work"));
    }

    #[test]
    fn go_key_blank_and_cancel_keep_both_accounts_and_the_session_choice() {
        let (scratch, mut view) = go_accounts("go-key-cancel");
        let file = scratch.0.join(FILE);
        let before = std::fs::read(&file).unwrap();
        view.login(
            "opencode-go",
            "/login opencode-go".into(),
            &mut Entries::default(),
        );
        keys(&mut view, &[Key::Up, Key::Enter, Key::Down, Key::Enter]);
        view.paste("third");
        keys(&mut view, &[Key::Enter]);
        view.paste("   ");
        keys(&mut view, &[Key::Enter]);
        assert!(rows(&view).contains("OpenCode Go key for third"));
        view.paste("test-go-key-cancelled");
        assert!(!rows(&view).contains("cancelled"));
        keys(&mut view, &[Key::Esc, Key::Esc, Key::Esc]);
        assert!(rows(&view).contains("OpenCode Go accounts"));
        assert_eq!(std::fs::read(file).unwrap(), before);
        assert_eq!(view.chat.selected_label("opencode-go"), Some("work"));
    }

    #[test]
    fn go_logout_discards_the_catalog_only_when_the_session_account_goes() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let (_scratch, mut view) = go_accounts("go-logout-catalog");
        let provider = "opencode-go";
        let grant = Credential::oauth(
            serde_json::json!({"plan_provider":provider,"access_token":"test-go-access","org_id":"test-org"}),
            None,
        ).unwrap();
        let mut store = view.sign_in_store();
        store
            .change(provider, Change::Add("work", &grant, true))
            .unwrap();
        let work = store.named(provider, "work").unwrap();
        view.chat
            .select_account(provider, "work", work.clone())
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        view.effort
            .go_loopback(listener.local_addr().unwrap().port());
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&socket).lines().map(Result::unwrap);
            assert_eq!(
                lines.next().unwrap(),
                "GET /inference/go/v1/models HTTP/1.1"
            );
            for _ in lines.take_while(|s| !s.is_empty()) {}
            let body = r#"{"object":"list","data":[{"id":"sample","name":"Allowed model"}]}"#;
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        });
        let models = view.effort.discover_go(&Interrupt::default()).unwrap();
        worker.join().unwrap();
        view.effort.refresh_go_for(&work, models);
        let listed = vec![format!("{provider}::sample")];
        view.picker.listed.insert(provider.into(), listed.clone());

        view.logout(
            "opencode-go home",
            "/logout opencode-go home".into(),
            &mut Entries::default(),
        );
        assert_eq!(view.chat.active().unwrap().id, "sample");
        assert_eq!(view.chat.selected_label(provider), Some("work"));
        assert_eq!(
            view.effort.go_model("sample").unwrap().name,
            "Allowed model"
        );
        assert_eq!(view.picker.listed.get(provider), Some(&listed));
        view.logout(
            provider,
            "/logout opencode-go".into(),
            &mut Entries::default(),
        );
        assert!(view.chat.active().is_none());
        assert!(!view.chat.has_access(provider));
        assert_eq!(view.chat.history(), &[Message::User("Earlier".into())]);
        assert!(view.effort.go_model("sample").is_none());
        assert!(!view.picker.listed.contains_key(provider));
    }

    #[test]
    fn go_key_removal_clears_the_dependent_model_without_substituting_the_default() {
        for target in ["panel", "opencode-go", "opencode-go work"] {
            let (_scratch, mut view) = go_accounts("go-key-removal");
            assert_eq!(view.chat.active().unwrap().provider, "opencode-go");
            if target == "panel" {
                view.login(
                    "opencode-go",
                    "/login opencode-go".into(),
                    &mut Entries::default(),
                );
                keys(
                    &mut view,
                    &[Key::Down, Key::Char('d'), Key::Down, Key::Enter],
                );
                assert!(rows(&view).contains("No account in use for OpenCode Go"));
                keys(&mut view, &[Key::Esc, Key::Esc]);
            } else {
                view.logout(target, format!("/logout {target}"), &mut Entries::default());
            }
            assert!(!view.chat.has_access("opencode-go"), "{target}");
            assert!(view.chat.active().is_none());
            assert_eq!(view.chat.history(), &[Message::User("Earlier".into())]);
            assert!(view.chat.submit("Next").is_err());
            let store = view.sign_in_store();
            assert!(store.named("opencode-go", "work").is_err());
            assert_eq!(
                store.load("opencode-go").unwrap().unwrap().secret(),
                "test-go-key-home"
            );
        }
    }

    #[test]
    fn go_key_logout_with_nothing_in_use_spares_the_saved_default() {
        let (_scratch, mut view) = go_accounts("go-key-repeat-logout");
        for _ in 0..2 {
            view.logout(
                "opencode-go",
                "/logout opencode-go".into(),
                &mut Entries::default(),
            );
        }
        assert!(!view.chat.has_access("opencode-go"));
        assert!(view.sign_in_store().named("opencode-go", "home").is_ok());
    }

    #[test]
    fn go_logout_with_nothing_in_use_spares_a_signed_out_default() {
        let (_scratch, mut view) = go_accounts("go-signed-out-repeat-logout");
        // The saved default needs a new sign-in, but this Session never used it.
        let blocked = Credential::oauth(
            serde_json::json!({"plan_provider":"opencode-go","access_token":"test-go-access","org_id":"test-org","reconnect_required":true}),
            None,
        )
        .unwrap();
        let mut store = view.sign_in_store();
        store
            .change("opencode-go", Change::Add("home", &blocked, true))
            .unwrap();
        let mut log = Entries::default();
        for _ in 0..2 {
            log.clear();
            view.logout("opencode-go", "/logout opencode-go".into(), &mut log);
        }
        assert_eq!(
            receipt(&log),
            "No account in use for OpenCode Go in this Session."
        );
        assert!(!view.chat.has_access("opencode-go"));
        let home = store.named("opencode-go", "home").unwrap();
        assert_eq!(home.authorization, blocked.authorization);
    }

    #[test]
    fn go_key_logout_of_another_account_keeps_the_session_choice() {
        let (_scratch, mut view) = go_accounts("go-key-other-account");
        view.logout(
            "opencode-go home",
            "/logout opencode-go home".into(),
            &mut Entries::default(),
        );
        let store = view.sign_in_store();
        assert!(store.named("opencode-go", "home").is_err());
        assert!(store.load("opencode-go").unwrap().is_none());
        assert_eq!(view.chat.active().unwrap().provider, "opencode-go");
        assert_eq!(view.chat.selected_label("opencode-go"), Some("work"));
        assert_eq!(view.chat.history(), &[Message::User("Earlier".into())]);
    }

    #[test]
    fn logout_after_panel_sign_in_removes_only_the_selected_account() {
        for (provider, line) in [("", "/logout"), ("openai", "/logout openai")] {
            let (_scratch, script, mut view) = session("panel-logout");
            let home = previous(&mut view);
            open(&mut view);
            keys(&mut view, &[Key::Up, Key::Enter, Key::Down, Key::Enter]);
            view.paste("work");
            keys(&mut view, &[Key::Enter]);
            view.paste("synthetic");
            let mut log = Entries::default();
            press(&mut view, Key::Enter, &mut log);
            assert_eq!(receipt(&log), SAVED);
            keys(&mut view, &[Key::Esc]);
            view.chat.restore(vec![Message::User("Earlier".into())]);
            log.clear();
            view.logout(provider, line.into(), &mut log);
            assert_eq!(
                receipt(&log),
                "Successfully logged out from your OpenAI account."
            );
            let store = view.sign_in_store();
            assert_eq!(store.accounts("openai").unwrap().len(), 1);
            assert_eq!(
                store.load("openai").unwrap().unwrap().account_id,
                Some(home)
            );
            assert!(view.chat.selected_label("openai").is_none());
            assert!(view.chat.active().is_none());
            assert!(view.chat.catalogs().is_empty());
            assert!(!view.chat.history().is_empty());
            assert!(view.chat.submit("Next").is_err());
            assert_eq!(script.connections.lock().unwrap().len(), 2);
            open(&mut view);
            assert!(!rows(&view).contains("✔"));
        }
    }

    #[test]
    fn logout_preserves_access_when_the_selected_revision_was_replaced() {
        let (_scratch, _, mut view) = session("panel-logout-replaced");
        assert_eq!(receipt(&key_login(&mut view, "synthetic")), SAVED);
        let mut store = view.sign_in_store();
        store
            .change(
                "openai",
                Change::Add("work", &Credential::api_key("other"), true),
            )
            .unwrap();
        let mut log = Entries::default();
        view.logout("", "/logout".into(), &mut log);
        assert!(receipt(&log).contains("Couldn't log out"));
        assert_eq!(view.chat.selected_label("openai"), Some("work"));
        assert!(view.chat.active().is_some());
        assert_eq!(store.accounts("openai").unwrap().len(), 1);
    }

    #[test]
    fn environment_only_row_connects_after_consent_without_inference() {
        for choice in [Key::Enter, Key::Char('s')] {
            let (_scratch, provider, mut view) = session("environment-only");
            view.chat
                .use_environment("openai", "TEST_SOURCE", Credential::api_key("synthetic"));
            view.open_connect("/connect".into());
            keys(&mut view, &[Key::Enter]);
            let list = rows(&view);
            assert!(list.contains("❯ 1. Environment key · TEST_SOURCE"));
            assert!(list.contains("2. Add account"));
            assert!(list.contains("Enter to use this Session"));
            assert!(
                !list.contains("synthetic") && !list.contains("rename") && !list.contains("remove")
            );
            keys(&mut view, &[Key::Char('n'), Key::Char('d')]);
            assert_eq!(rows(&view), list);
            if choice == Key::Char('s') {
                view.chat.restore(vec![Message::User("Earlier".into())]);
                keys(&mut view, &[choice]);
                assert!(rows(&view).contains("❯ No"));
                keys(&mut view, &[Key::Enter]);
                assert_eq!(rows(&view), list);
                assert!(provider.connections.lock().unwrap().is_empty());
                keys(&mut view, &[choice, Key::Down]);
            }
            keys(&mut view, &[Key::Enter]);
            assert_eq!(*provider.connections.lock().unwrap(), ["environment"]);
            assert!(provider.requests.lock().unwrap().is_empty());
            assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
            open(&mut view);
            assert!(rows(&view).contains("TEST_SOURCE · ✔ In use here"));
        }
    }

    #[test]
    fn saved_and_environment_rows_wrap_over_actions_only() {
        let (_scratch, _, mut view) = pair("account-list");
        view.chat.use_environment(
            "openai",
            "OPENAI_API_KEY",
            Credential::api_key("synthetic-environment"),
        );
        let work = view.sign_in_store().named("openai", "work").unwrap();
        view.chat.select_account("openai", "work", work).unwrap();
        open(&mut view);
        let list = rows(&view);
        assert!(list.contains("❯ 1. home · API key · User default"));
        assert!(list.contains("2. work · Codex subscription · ✔ In use here"));
        assert!(list.contains("Environment key · OPENAI_API_KEY"));
        assert!(!list.contains("synthetic"));
        keys(&mut view, &[Key::Up]);
        assert!(rows(&view).contains("❯ 5. Add account"));
        keys(&mut view, &[Key::Down]);
        assert!(rows(&view).contains("❯ 1. home"));
        // Over the switch, from the row that adds an account.
        keys(&mut view, &[Key::Up, Key::Up, Key::Up]);
        let Some(Panel::Accounts(panel)) = &mut view.panel else {
            unreachable!()
        };
        let script = Arc::new(Script::default());
        panel.script = Some(script.clone());
        keys(&mut view, &[Key::Char('c')]);
        let until = Instant::now() + Duration::from_secs(5);
        while rows(&view).contains("Checking") {
            assert!(Instant::now() < until);
            view.poll(
                Instant::now(),
                &mut Entries::default(),
                &mut Default::default(),
                false,
            );
            thread::yield_now();
        }
        assert!(rows(&view).contains("Environment key · connection OK"));
        assert_eq!(*script.connections.lock().unwrap(), ["environment"]);
        assert_eq!(view.chat.selected_label("openai"), Some("work"));
        keys(&mut view, &[Key::Char('s')]);
        assert!(view.chat.selected_label("openai").is_none());
        assert!(view.sign_in_store().accounts("openai").unwrap()[0].default);
        open(&mut view);
        assert!(rows(&view).contains("OPENAI_API_KEY · ✔ In use here"));
    }

    #[test]
    fn only_enter_changes_the_reopened_default() {
        let (_scratch, _, mut view) = pair("account-default");
        open(&mut view);
        keys(&mut view, &[Key::Down, Key::Enter]);
        assert_eq!(view.chat.selected_label("openai"), Some("work"));
        open(&mut view);
        keys(&mut view, &[Key::Char('s')]);
        assert_eq!(view.chat.selected_label("openai"), Some("home"));
        open(&mut view);
        assert!(rows(&view).contains("home · API key · ✔ In use here"));
        assert!(rows(&view).contains("work · Codex subscription · User default"));
        let store = view.sign_in_store();
        assert_eq!(
            store.load("openai").unwrap().unwrap().account_id,
            store.named("openai", "work").unwrap().account_id
        );
    }

    #[test]
    fn no_connection_or_default_change_until_yes() {
        for choice in [Key::Enter, Key::Char('s')] {
            let (_scratch, provider, mut view) = pair("account-consent");
            let store = view.sign_in_store();
            let work = store.named("openai", "work").unwrap().account_id.unwrap();
            view.chat.restore(vec![Message::User("Earlier".into())]);
            open(&mut view);
            keys(&mut view, &[Key::Down, choice]);
            assert_eq!(view.panel(120).unwrap()[3], " ❯ No");
            assert_eq!(provider.connections.lock().unwrap().len(), 1);
            keys(&mut view, &[Key::Enter]);
            assert!(rows(&view).contains("❯ 2. work"));
            assert!(store.accounts("openai").unwrap()[0].default);
            assert_eq!(provider.connections.lock().unwrap().len(), 1);
            keys(&mut view, &[choice, Key::Up]);
            assert_eq!(provider.connections.lock().unwrap().len(), 1);
            keys(&mut view, &[Key::Enter]);
            assert_eq!(provider.connections.lock().unwrap()[1], work);
            assert!(provider.requests.lock().unwrap().is_empty());
            assert_eq!(
                store.accounts("openai").unwrap()[1].default,
                choice == Key::Enter
            );
            send(&mut view);
            assert_eq!(*provider.requests.lock().unwrap(), [work]);
        }
    }

    #[test]
    fn rename_preserves_the_selected_id_and_default() {
        let (_scratch, _, mut view) = pair("account-rename");
        let store = view.sign_in_store();
        let id = store.accounts("openai").unwrap()[0].id.clone();
        open(&mut view);
        keys(&mut view, &[Key::Char('s')]);
        open(&mut view);
        keys(&mut view, &[Key::Char('n'), Key::Char('x'), Key::Esc]);
        assert!(rows(&view).contains("home ·"));
        keys(&mut view, &[Key::Char('n')]);
        view.paste("work");
        keys(&mut view, &[Key::Enter]);
        assert!(rows(&view).contains("already exists"));
        keys(&mut view, &[Key::Backspace, Key::Char('d'), Key::Enter]);
        let renamed = &store.accounts("openai").unwrap()[0];
        assert_eq!(renamed.id, id);
        assert_eq!(view.chat.selected_label("openai"), Some("word"));
        assert!(rows(&view).contains("word · API key · ✔ In use here · User default"));
    }

    #[test]
    fn active_removal_shows_any_revoke_warning_before_the_route_notice() {
        let route = "No account in use for OpenAI in this Session.";
        let warning = "The sign-in service did not revoke the sign-in (HTTP 500). \
                       The account is removed from this computer.";
        for (status, expected) in [
            ("200 OK", route.to_owned()),
            ("500 Internal Server Error", format!("{warning} {route}")),
        ] {
            enrollment::with_panel_revoke(status, |plan| {
                let (_scratch, _, mut view) = session("active-removal");
                view.sign_in_store()
                    .change("openai", Change::Add("work", &plan, false))
                    .unwrap();
                view.chat.login("openai").unwrap();
                view.open_connect("/connect".into());
                keys(&mut view, &[Key::Enter]);
                assert!(rows(&view).contains("work · Codex subscription · ✔ In use here"));
                keys(&mut view, &[Key::Char('d'), Key::Down, Key::Enter]);
                let panel = view.panel(120).unwrap();
                let footer = panel
                    .iter()
                    .position(|row| row.contains("Esc to go back"))
                    .unwrap();
                assert_eq!(panel[footer + 1..].concat(), format!("  {expected}"));
            });
        }
    }

    #[test]
    fn removal_requires_explicit_confirmation_and_drops_only_that_route() {
        let (_scratch, provider, mut view) = pair("account-delete");
        let store = view.sign_in_store();
        let work = store.named("openai", "work").unwrap().account_id.unwrap();
        open(&mut view);
        keys(&mut view, &[Key::Char('d')]);
        assert!(rows(&view).contains("Remove saved sign-in for home?"));
        assert!(rows(&view).contains("❯ Keep"));
        keys(
            &mut view,
            &[Key::Down, Key::Esc, Key::Char('d'), Key::Enter],
        );
        assert_eq!(store.accounts("openai").unwrap().len(), 2);
        keys(&mut view, &[Key::Char('d'), Key::Down, Key::Enter]);
        assert_eq!(store.accounts("openai").unwrap().len(), 1);
        assert!(rows(&view).contains("No account in use"));
        assert!(!rows(&view).contains("✔"));
        assert!(view.chat.active().is_none());
        assert!(view.chat.submit("Next").is_err());
        assert_eq!(provider.connections.lock().unwrap().len(), 1);
        keys(&mut view, &[Key::Char('s')]);
        send(&mut view);
        assert_eq!(*provider.requests.lock().unwrap(), [work]);
    }

    #[test]
    fn removing_a_session_choice_does_not_fall_back_to_the_default() {
        let (_scratch, provider, mut view) = pair("account-no-fallback");
        open(&mut view);
        keys(&mut view, &[Key::Down, Key::Char('s')]);
        open(&mut view);
        keys(&mut view, &[Key::Down, Key::Char('d'), Key::Up, Key::Enter]);
        assert!(rows(&view).contains("home · API key · User default"));
        assert!(!rows(&view).contains("✔"));
        assert!(view.chat.submit("Next").is_err());
        assert_eq!(provider.connections.lock().unwrap().len(), 2);
        assert!(provider.requests.lock().unwrap().is_empty());
        keys(&mut view, &[Key::Esc]);
        assert!(rows(&view).contains("❯ 1. OpenAI · Not in use here · 1 saved"));
    }

    #[test]
    fn removal_cannot_follow_a_label_to_a_different_id() {
        let (_scratch, _, mut view) = pair("account-reused-label");
        open(&mut view);
        keys(&mut view, &[Key::Char('d'), Key::Down]);
        let mut store = view.sign_in_store();
        store
            .change("openai", Change::Rename("home", "personal"))
            .unwrap();
        store
            .change("openai", Change::Rename("work", "home"))
            .unwrap();
        keys(&mut view, &[Key::Enter]);
        assert_eq!(store.accounts("openai").unwrap().len(), 2);
        assert!(view.chat.active().is_some());
    }

    #[test]
    fn add_opens_methods_and_back_restores_accounts_then_providers() {
        let (_scratch, provider, mut view) = pair("account-add");
        open(&mut view);
        keys(&mut view, &[Key::Up]);
        let mut log = Entries::default();
        press(&mut view, Key::Enter, &mut log);
        assert!(log.is_empty());
        assert!(rows(&view).contains("Sign in to OpenAI"));
        keys(&mut view, &[Key::Esc]);
        assert!(rows(&view).contains("❯ 4. Add account"));
        keys(&mut view, &[Key::Esc]);
        assert!(rows(&view).contains("❯ 1. OpenAI"));
        assert_eq!(provider.connections.lock().unwrap().len(), 1);
    }

    #[test]
    fn check_uses_the_focused_account_without_a_turn() {
        let (_scratch, provider, mut view) = pair("account-check");
        let work = view
            .sign_in_store()
            .named("openai", "work")
            .unwrap()
            .account_id
            .unwrap();
        open(&mut view);
        let Some(Panel::Accounts(panel)) = &mut view.panel else {
            unreachable!()
        };
        panel.script = Some(provider.clone());
        keys(&mut view, &[Key::Down, Key::Char('c')]);
        let until = Instant::now() + Duration::from_secs(5);
        while rows(&view).contains("Checking") {
            assert!(Instant::now() < until);
            view.poll(
                Instant::now(),
                &mut Entries::default(),
                &mut Default::default(),
                false,
            );
            thread::yield_now();
        }
        assert!(rows(&view).contains("connection OK"));
        assert_eq!(provider.connections.lock().unwrap()[1], work);
        assert!(provider.requests.lock().unwrap().is_empty());
        assert!(rows(&view).contains("home · API key · ✔ In use here"));
        keys(&mut view, &[Key::Char('c'), Key::Esc]);
        view.poll(
            Instant::now(),
            &mut Entries::default(),
            &mut Default::default(),
            false,
        );
        assert!(!rows(&view).contains("Checking"));
        assert!(!rows(&view).contains("connection OK"));
        assert!(rows(&view).contains("❯ 2. work"));
    }
}

#[test]
fn only_yes_changes_the_recipient_with_history() {
    for (keys, yes) in [
        (&[Key::Enter][..], false),
        (&[Key::Up, Key::Esc], false),
        (&[Key::Down, Key::Enter], true),
    ] {
        let (_scratch, provider, mut view) = session("sign-in-history");
        let home = previous(&mut view);
        view.chat.restore(vec![Message::User("Earlier".into())]);
        let mut log = key_login(&mut view, "synthetic");
        assert!(log.is_empty());
        let work = view
            .sign_in_store()
            .named("openai", "work")
            .unwrap()
            .account_id
            .unwrap();
        assert_eq!(view.panel(120).unwrap()[3], " ❯ No");
        for &key in keys {
            assert_eq!(
                *provider.connections.lock().unwrap(),
                std::slice::from_ref(&home)
            );
            assert!(provider.requests.lock().unwrap().is_empty());
            press(&mut view, key, &mut log);
        }
        assert_eq!(
            receipt(&log),
            if yes {
                SAVED
            } else {
                "Saved openai account work. Account unchanged."
            }
        );
        send(&mut view);
        assert_eq!(
            *provider.requests.lock().unwrap(),
            [if yes { work } else { home }]
        );
        assert!(view.sign_in_store().named("openai", "work").is_ok());
    }
}
