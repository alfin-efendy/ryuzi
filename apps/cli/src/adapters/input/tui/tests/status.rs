//! /status: the recorded strip and Status rows, tabs, scrolling, and read-only opening.
use super::*;
use serde_json::Value;

const SECRET: &str = "synthetic-status-environment-key-value-never-drawn";
const MODEL: &str = "claude-opus-5-5";

fn recording(name: &str) -> Value {
    let path = format!("../../tests/fixtures/{name}-120x40.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn status_provider() -> Arc<Recording> {
    Recording::new("anthropic", "Anthropic", &[MODEL], Some(MODEL)).shared()
}

fn open_with(
    boot: &mut Boot,
    provider: Arc<Recording>,
    store: Box<dyn CredentialStore>,
    env: bool,
) -> (Shell<'_>, Arc<Recording>) {
    let mut chat = chat_over(std::slice::from_ref(&provider), store);
    if env {
        chat.use_environment(
            "anthropic",
            "ANTHROPIC_API_KEY",
            Credential::api_key(SECRET),
        );
    }
    chat.login("anthropic").unwrap();
    chat.choose(MODEL).unwrap();
    let (conversation, _) = talk(chat);
    (shell(boot, conversation), provider)
}

fn saved_store() -> Box<dyn CredentialStore> {
    Box::new(Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY)))
}

struct WatchStore {
    inner: Memory,
    quota_reads: Arc<std::sync::atomic::AtomicUsize>,
    writes: Arc<std::sync::atomic::AtomicUsize>,
}

impl CredentialStore for WatchStore {
    fn quota(
        &self,
        provider: &str,
        key: &Credential,
        model: &str,
    ) -> Option<crate::application::combo::QuotaSnapshot> {
        self.quota_reads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.inner.quota(provider, key, model)
    }

    fn load(
        &self,
        provider: &str,
    ) -> Result<Option<Credential>, crate::application::chat::StoreError> {
        self.inner.load(provider)
    }

    fn save(
        &mut self,
        provider: &str,
        credential: &Credential,
    ) -> Result<(), crate::application::chat::StoreError> {
        self.writes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.inner.save(provider, credential)
    }

    fn remove(&mut self, provider: &str) -> Result<bool, crate::application::chat::StoreError> {
        self.writes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.inner.remove(provider)
    }
}

fn row_index(screen: &[String], prefix: &str) -> Option<usize> {
    screen.iter().position(|row| row.starts_with(prefix))
}

fn pad_to_value(label: &str, value: &str) -> String {
    let prefix = format!("  {label}:");
    let spaces = 30usize.saturating_sub(prefix.len());
    format!("{prefix}{}{value}", " ".repeat(spaces))
}

#[test]
fn status_panel_replays_the_recorded_strip_and_status_rows() {
    let fixture = recording("access/status-and-logout-interactive");
    let expected = &fixture["cases"][0]["launch1"][1]["rows"];
    let scratch = Scratch::new("status-replay");
    std::fs::create_dir_all(scratch.0.join("profile")).unwrap();
    std::fs::write(
        scratch.0.join("profile/settings.json"),
        "{\"theme\": \"auto\"}",
    )
    .unwrap();
    let mut boot = Boot::default();
    let provider = status_provider();
    let (mut shell, provider) = open_with(&mut boot, provider, Box::new(Memory::default()), true);
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.join("profile"));
    shell.session = "session-id".into();
    let before = shell.transcript.clone();
    let effects = shell.enter("/status");
    assert!(
        matches!(&effects[..], [Effect::History(line)] if line.text() == "/status"),
        "{effects:?}"
    );
    assert!(shell.conversation.modal());
    assert_eq!(shell.transcript, before);
    let screen = shell.screen();
    // The compared recorded rows: the strip, version, session name/ID/kind, cwd, the
    // environment key's source (never its value), setting sources, diagnostics and hint.
    assert_eq!(screen[2], "▔".repeat(WIDTH));
    assert_eq!(screen[3], expected["3"].as_str().unwrap(), "recorded strip");
    assert_eq!(
        screen[5],
        expected["5"]
            .as_str()
            .unwrap()
            .replace("{version}", view::VERSION)
    );
    assert_eq!(screen[6], expected["6"].as_str().unwrap());
    assert_eq!(
        screen[7],
        expected["7"]
            .as_str()
            .unwrap()
            .replace("{sessionId}", "session-id")
    );
    assert_eq!(screen[8], expected["8"].as_str().unwrap());
    assert_eq!(screen[9], pad_to_value("cwd", &scratch.0.to_string_lossy()));
    assert_eq!(screen[10], expected["12"].as_str().unwrap());
    assert_eq!(
        row_index(&screen, "  Setting sources:").map(|at| screen[at].as_str()),
        Some(pad_to_value("Setting sources", "User settings").as_str())
    );
    assert!(screen.iter().any(|row| row == "  System diagnostics"));
    assert_eq!(
        row_index(&screen, "  ←/→ to switch · Esc to close"),
        Some(row_index(&screen, "  System diagnostics").unwrap() + 2)
    );
    assert!(!screen.join("\n").contains(SECRET));
    // Recorded rows Ryuzi lacks: peer address, auth token, base URL and proxy (addresses are
    // not drawn), remote managed settings and organization policy (no managed policy),
    // auto mode and vendor features, and the auto-update permission warning (no updater).
    for absent in [
        "Peer address:",
        "Auth token:",
        "Anthropic base URL:",
        "Proxy:",
        "Managed settings (remote):",
        "Organization policy:",
        "Auto mode server:",
        "Features:",
        "auto-updates",
    ] {
        assert!(
            !screen.iter().any(|row| row.contains(absent)),
            "unexpected {absent} in {screen:#?}"
        );
    }
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    assert_eq!(shell.transcript, before);
    assert!(provider.requests().is_empty());
}

#[test]
fn status_panel_replays_the_recorded_tab_strip_and_inverse_spans() {
    let fixture = recording("settings/status-config-and-cost");
    let screens = &fixture["screens"];
    let mut boot = Boot::default();
    let (mut shell, _) = open_with(&mut boot, status_provider(), saved_store(), false);
    let strip = screens["configViaTab"]["rows"]["3"].as_str().unwrap();
    shell.enter("/status");
    let check = |shell: &Shell, name: &str, _cols: usize| {
        let screen = shell.screen();
        assert_eq!(screen[3], strip, "{name}: strip");
        let expected = &screens[name]["inverse"][0];
        let start = expected[1].as_u64().unwrap() as usize;
        let end = expected[2].as_u64().unwrap() as usize;
        let want: Vec<(usize, usize)> = (start..end).map(|col| (3, col)).collect();
        assert_eq!(shell.inverse(), want, "{name}: inverse");
    };
    check(&shell, "status", 0);
    shell.key(Key::Tab);
    check(&shell, "configViaTab", 0);
    // Ryuzi cannot fill Config or Stats: each shows the one deliberate line.
    assert_eq!(shell.screen()[5], "  Not available in this build yet.");
    shell.key(Key::Tab);
    let usage = shell.screen();
    assert_eq!(
        shell.inverse(),
        (29..36).map(|col| (3, col)).collect::<Vec<_>>()
    );
    assert_eq!(usage[3], strip);
    assert!(usage.iter().any(|row| row == "  Session"), "{usage:#?}");
    assert!(!usage.iter().any(|row| row.contains("redeem")));
    shell.key(Key::Tab);
    check(&shell, "statsViaTab", 0);
    assert_eq!(shell.screen()[5], "  Not available in this build yet.");
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
}

#[test]
fn status_panel_traversal_back_and_escape_from_every_tab() {
    let mut boot = Boot::default();
    let provider = status_provider();
    let (mut shell, provider) = open_with(&mut boot, provider, saved_store(), false);
    shell.enter("/status");
    let status = (11..19).map(|col| (3, col)).collect::<Vec<_>>();
    let config = (20..28).map(|col| (3, col)).collect::<Vec<_>>();
    let usage = (29..36).map(|col| (3, col)).collect::<Vec<_>>();
    let stats = (37..44).map(|col| (3, col)).collect::<Vec<_>>();
    assert_eq!(shell.inverse(), status);
    shell.key(Key::Esc);
    shell.enter("/usage");
    assert_eq!(shell.inverse(), usage);
    shell.conversation.drawn();
    shell.key(Key::Left);
    shell.key(Key::Left);
    assert_eq!(shell.inverse(), status);
    shell.key(Key::Right);
    assert_eq!(shell.inverse(), config);
    shell.key(Key::Right);
    assert_eq!(shell.inverse(), usage);
    shell.key(Key::Right);
    assert_eq!(shell.inverse(), stats);
    shell.key(Key::Right);
    assert_eq!(shell.inverse(), status, "Right wraps");
    shell.key(Key::Left);
    assert_eq!(shell.inverse(), stats, "Left wraps");

    for (steps, expected) in [
        (0, status.clone()),
        (1, config.clone()),
        (2, usage.clone()),
        (3, stats.clone()),
    ] {
        // Each traversal: Tab forward, then Left/Right back.
        shell.key(Key::Esc);
        assert!(!shell.conversation.modal());
        shell.enter("/status");
        for _ in 0..steps {
            shell.key(Key::Tab);
        }
        assert_eq!(shell.inverse(), expected);
        if steps > 0 {
            let previous =
                [status.clone(), config.clone(), usage.clone(), stats.clone()][steps - 1].clone();
            shell.key(Key::Left);
            assert_eq!(shell.inverse(), previous);
            shell.key(Key::Right);
            assert_eq!(shell.inverse(), expected);
            shell.key(Key::BackTab);
            assert_eq!(shell.inverse(), previous);
            shell.key(Key::Right);
            assert_eq!(shell.inverse(), expected);
        }
        let before = shell.transcript.clone();
        shell.key(Key::Esc);
        assert!(!shell.conversation.modal());
        assert_eq!(shell.transcript, before);
        assert!(shell.inverse().contains(&(37, 2)));
    }
    assert!(provider.requests().is_empty());
}

#[test]
fn status_hides_an_unlabelled_saved_account_id() {
    let mut boot = Boot::default();
    let mut key = Credential::api_key(ANTHROPIC_KEY);
    key.account_id = Some("internal-id".into());
    let store = Box::new(Memory::default().with("anthropic", key));
    let (mut shell, _) = open_with(&mut boot, status_provider(), store, false);
    shell.enter("/status");
    let screen = shell.screen().join("\n");
    assert!(screen.contains("Anthropic / Saved account · API key"));
    assert!(!screen.contains("internal-id"));
}

#[test]
fn status_panel_environment_key_row_present_and_absent() {
    let mut boot = Boot::default();
    let (mut shell, provider) = open_with(
        &mut boot,
        status_provider(),
        Box::new(Memory::default()),
        true,
    );
    shell.enter("/status");
    let present = shell.screen();
    let key_row = row_index(&present, "  API key:").unwrap();
    assert_eq!(
        present[key_row],
        pad_to_value("API key", "ANTHROPIC_API_KEY")
    );
    assert!(!present.join("\n").contains(SECRET));
    assert!(present[key_row + 1].starts_with("  Provider / account:"));
    assert!(!present.iter().any(|row| row.contains("synthetic-status")));
    let model_at = row_index(&present, "  Model:").unwrap();
    shell.key(Key::Esc);
    assert!(provider.requests().is_empty());

    let mut boot2 = Boot::default();
    let (mut shell2, _) = open_with(&mut boot2, status_provider(), saved_store(), false);
    shell2.enter("/status");
    let absent = shell2.screen();
    assert!(row_index(&absent, "  API key:").is_none(), "{absent:#?}");
    assert!(!absent.join("\n").contains("ANTHROPIC_API_KEY"));
    let model_at_absent = row_index(&absent, "  Model:").unwrap();
    assert_eq!(model_at, model_at_absent + 1, "later rows move up");
    assert!(!absent.join("\n").contains(SECRET));
    shell2.key(Key::Esc);
}

#[test]
fn status_panel_long_value_wraps_under_its_column() {
    let long = format!("D:\\{}", "a".repeat(100));
    let mut boot = Boot::default();
    let (mut shell, _) = open_with(&mut boot, status_provider(), saved_store(), false);
    shell.workspace = PathBuf::from(&long);
    shell.enter("/status");
    let screen = shell.screen();
    let at = row_index(&screen, "  cwd:").unwrap();
    let first = pad_to_value("cwd", &long[..88]);
    assert_eq!(screen[at], first);
    assert_eq!(screen[at + 1], format!("{}{}", " ".repeat(30), &long[88..]));
    assert!(screen[at].chars().count() <= WIDTH);
    assert!(screen[at + 1].chars().count() <= WIDTH);
    shell.key(Key::Esc);
}

#[test]
fn status_panel_combo_replaces_the_model_row() {
    let (chat, _, _) = round_robin_chat();
    let (conversation, _) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/status");
    let screen = shell.screen();
    let combo = row_index(&screen, "  Combo:").expect("Combo row");
    assert!(screen[combo].contains("team"), "{screen:#?}");
    assert!(row_index(&screen, "  Model:").is_none(), "{screen:#?}");
    shell.key(Key::Esc);
}

#[test]
fn status_panel_shows_account_label_kind_model_effort_servers_and_warnings() {
    let provider = status_provider();
    let mut chat = chat_over(std::slice::from_ref(&provider), saved_store());
    chat.login("anthropic").unwrap();
    let plan = Credential::oauth(
        serde_json::json!({
            "plan_provider": "anthropic",
            "access_token": "synthetic-plan-token-never-drawn",
        }),
        Some("account-id-not-drawn".into()),
    )
    .unwrap();
    chat.select_account("anthropic", "work", plan).unwrap();
    chat.choose(MODEL).unwrap();
    let settings = serde_json::json!({
        "modelSettings": {
            format!("anthropic::{MODEL}"):
                {"effortLevels": ["low", "medium", "high"], "defaultEffort": "high"}
        }
    });
    let effort = crate::adapters::output::catalog::Effort::from_settings(&settings);
    let (conversation, _) = talk(chat);
    let conversation = conversation.with_effort(effort);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/status");
    let screen = shell.screen();
    let account = row_index(&screen, "  Provider / account:").unwrap();
    assert_eq!(
        screen[account],
        pad_to_value(
            "Provider / account",
            "Anthropic / work · Claude subscription"
        )
    );
    let model = row_index(&screen, "  Model:").unwrap();
    assert_eq!(
        screen[model],
        pad_to_value("Model", &format!("{MODEL} · High effort"))
    );
    assert!(!screen.join("\n").contains("synthetic-plan-token"));
    assert!(!screen.join("\n").contains("account-id-not-drawn"));
    shell.key(Key::Esc);

    let mut snapshot = super::super::status::Snapshot::empty();
    snapshot.mcp_servers = vec!["probe".into(), "other".into()];
    snapshot.warnings = vec!["First setup warning".into()];
    let panel = super::super::status::Panel::new(snapshot, super::super::status::Tab::Status);
    let rows = panel.rows(WIDTH, HEIGHT, Vec::new(), None);
    assert!(rows.contains(&pad_to_value("MCP servers", "probe, other")));
    let diagnostics = rows
        .iter()
        .position(|row| row == "  System diagnostics")
        .unwrap();
    assert_eq!(rows[diagnostics + 1], "  ⚠ First setup warning");
    assert_eq!(
        rows.iter()
            .filter(|row| row.contains("←/→ to switch"))
            .count(),
        1
    );
}

#[test]
fn status_panel_up_and_down_scroll_overflow() {
    let mut snapshot = super::super::status::Snapshot::empty();
    snapshot.session_id = "session-id".into();
    snapshot.cwd = "D:\\ws".into();
    snapshot.model = Some("probe".into());
    snapshot.setting_sources = vec!["User settings".into()];
    snapshot.warnings = (0..20).map(|i| format!("warning {i}")).collect();
    let mut panel = super::super::status::Panel::new(snapshot, super::super::status::Tab::Status);
    let top = panel.rows(WIDTH, 10, Vec::new(), None);
    // The screen holds 3 body rows between the 3 fixed header rows and the 2-row hint.
    assert!(top[3].starts_with("  Version:"));
    assert!(top[5].starts_with("  Session ID:"));
    assert_eq!(top[7], "  ←/→ to switch · Esc to close");
    panel.key(Key::WheelDown);
    let wheeled = panel.rows(WIDTH, 10, Vec::new(), None);
    assert_ne!(wheeled, top);
    panel.key(Key::WheelUp);
    assert_eq!(panel.rows(WIDTH, 10, Vec::new(), None), top);
    panel.key(Key::PageDown);
    for _ in 0..2 {
        panel.key(Key::Down);
    }
    assert_eq!(panel.rows(WIDTH, 10, Vec::new(), None), wheeled);
    panel.key(Key::WheelUp);
    panel.key(Key::Down);
    let down = panel.rows(WIDTH, 10, Vec::new(), None);
    assert!(down[3].starts_with("  Session name:"));
    assert_ne!(top, down);
    panel.key(Key::Up);
    assert_eq!(panel.rows(WIDTH, 10, Vec::new(), None), top);
    for _ in 0..100 {
        panel.key(Key::Down);
    }
    let bottom = panel.rows(WIDTH, 10, Vec::new(), None);
    assert!(bottom[5].contains("warning 19"), "{bottom:#?}");
    panel.key(Key::Down);
    assert_eq!(panel.rows(WIDTH, 10, Vec::new(), None), bottom);
    panel.key(Key::Up);
    assert_ne!(panel.rows(WIDTH, 10, Vec::new(), None), bottom);
}

#[test]
fn status_panel_opens_without_requests_or_transcript_changes() {
    let mut boot = Boot::default();
    let provider = status_provider();
    let quota_reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let writes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let store = Box::new(WatchStore {
        inner: Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY)),
        quota_reads: quota_reads.clone(),
        writes: writes.clone(),
    });
    let (mut shell, provider) = open_with(&mut boot, provider, store, false);
    let before = shell.transcript.clone();
    let effects = shell.enter("/status");
    assert_eq!(effects, [Effect::History("/status".into())]);
    assert!(shell.conversation.modal());
    assert!(provider.requests().is_empty());
    assert_eq!(quota_reads.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert_eq!(writes.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert_eq!(shell.transcript, before);
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    assert!(provider.requests().is_empty());
    assert_eq!(quota_reads.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert_eq!(writes.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert_eq!(shell.transcript, before);
}
