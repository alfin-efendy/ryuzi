#[cfg(test)]
use super::super::antigravity::{quota_summary, AntigravityWindows};
use super::*;
#[cfg(test)]
use crate::adapters::output::profile::tests::Scratch;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;
#[cfg(test)]
use usage::date;

fn key() -> Credential {
    let mut key = Credential::api_key("synthetic-access");
    key.account_id = Some("test-account".into());
    key.revision = Some("first".into());
    key
}

fn fake(provider: &str, replies: Vec<Value>) -> (Client, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let root = std::env::var_os("RYUZI_TEST_ROOT")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join(format!("plan-{}", history::new_session_id()));
    fs::create_dir_all(&root).unwrap();
    let mut client = Client::new(provider, &key(), root).unwrap();
    client.endpoint =
        Endpoint::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    // The usage requests present the same client as the Model requests do.
    let user_agent = if provider == "openai" {
        crate::adapters::output::openai::codex_user_agent()
    } else {
        "claude-cli/2.1.337 (external, cli)".to_owned()
    };
    let cache = client.path.clone();
    let server = thread::spawn(move || {
        let mut calls = Vec::new();
        for body in replies {
            let (mut socket, _) = listener.accept().unwrap();
            let mut input = BufReader::new(&socket);
            let mut request = String::new();
            while !request.ends_with("\r\n\r\n") {
                assert_ne!(input.read_line(&mut request).unwrap(), 0);
            }
            let len = request
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|v| v.parse().ok())
                })
                .unwrap_or(0);
            input.take(len).read_to_string(&mut request).unwrap();
            assert!(request.contains("Authorization: Bearer synthetic-access"));
            assert!(request.contains(&format!("User-Agent: {user_agent}")));
            calls.push(request);
            // A reply marked `_peek` records the cache as it stood when its request arrived.
            if body["_peek"] == true {
                calls.push(fs::read_to_string(&cache).unwrap_or_default());
            }
            if !body.is_null() {
                let status = body["_status"].as_u64().unwrap_or(200);
                let data = body.to_string();
                write!(
                    socket,
                    "HTTP/1.1 {status} response\r\nContent-Length: {}\r\n\r\n{data}",
                    data.len()
                )
                .unwrap();
            }
        }
        calls
    });
    (client, server)
}

#[cfg(test)]
fn sample(provider: &str) -> AccountUsage {
    AccountUsage::new(provider, "Work", true)
}

#[cfg(test)]
fn report_for(client: &Client) -> Result<String, String> {
    let provider = if client.codex { "openai" } else { "anthropic" };
    client
        .quota(sample(provider))
        .map(|account| render_account_usage(&account, true).join("\n") + "\n")
}

#[cfg(test)]
fn usage(used: u64) -> Value {
    json!({"plan_type":"plus","rate_limit":{"primary_window":{"used_percent":used,"reset_at":4102444800u64},
        "secondary_window":{"used_percent":50}},"code_review_rate_limit":{"limit_reached":true,"primary_window":{"used_percent":100}}})
}

pub struct UsageClient(Client);

impl UsageClient {
    pub fn new(replies: Vec<Value>) -> (Self, thread::JoinHandle<Vec<String>>) {
        let (client, server) = fake("openai", replies);
        (Self(client), server)
    }

    pub fn quota(&self, account: AccountUsage) -> Result<AccountUsage, String> {
        self.0.quota(account)
    }

    pub fn cached(&self, account: AccountUsage) -> Option<AccountUsage> {
        Some(account.with_row(&usage::load(&self.0.path)?))
    }
}

pub fn rich_usage() -> Value {
    json!({
        "plan_type": "plus", "ignored": "private",
        "rate_limit": {
            "primary_window": {"used_percent": 25, "limit_window_seconds": 17999, "reset_at": 4102444800u64},
            "secondary_window": {"used_percent": 50, "limit_window_seconds": 604800, "reset_at": 4102531200u64}
        },
        "additional_rate_limits": [
            {"limit_name": "Fast requests", "metered_feature": "fast", "normal_model_slug": "model-a",
             "rate_limit": {"primary_window": {"used_percent": 10, "limit_window_seconds": 60},
                            "secondary_window": {"used_percent": 65, "reset_at": 4102444800u64}}},
            {"limit_name": 42, "rate_limit": {"primary_window": {"used_percent": 88}}},
            {"limit_name": "Deep review", "metered_feature": "review", "normal_model_slug": "model-b",
             "rate_limit": {"primary_window": {"used_percent": 20, "limit_window_seconds": -1, "reset_at": "bad"}}}
        ],
        "credits": {"has_credits": true, "unlimited": false, "balance": "12.50"}
    })
}

/// A process that another thread starts shares the open file of the lock, as a duplicate of its
/// handle does, until it runs its program.
#[cfg(unix)]
#[test]
fn a_finished_subscription_operation_leaves_no_lock_to_a_started_process() {
    let root = Scratch::new("plan-lock");
    let client = Client::new("openai", &key(), root.0.clone()).unwrap();
    let pending = client.lock().unwrap();
    let _inherited = pending.0.try_clone().unwrap();
    assert!(client.lock().is_err());
    drop(pending);
    assert_eq!(client.lock().err(), None);
}

#[test]
fn codex_usage_keeps_window_lengths_models_and_ordinary_credits() {
    let (client, server) = fake("openai", vec![rich_usage(), json!({"available_count": 0})]);
    let text = report_for(&client).unwrap();
    server.join().unwrap();
    assert_eq!(text, format!("openai subscription · Work · plus\n5 hour · 25% used · resets {}\nWeekly · 50% used · resets {}\nFast requests 0.02 hour · 10% used\nFast requests secondary · 65% used · resets {}\nDeep review primary · 20% used\nCredits: 12.50\n", date(Some(4102444800)), date(Some(4102531200)), date(Some(4102444800))));
    let row = usage::load(&client.path).unwrap();
    assert_eq!(row["plan"], "plus");
    assert_eq!(row["session"]["minutes"], 300);
    assert_eq!(row["weekly"]["minutes"], 10080);
    assert_eq!(row["credits"], rich_usage()["credits"]);
    let extra = row["additional"].as_array().unwrap();
    assert_eq!(extra.len(), 2);
    assert_eq!(extra[0]["normal_model_slug"], "model-a");
    assert_eq!(extra[0]["metered_feature"], "fast");
    assert_eq!(extra[0]["session"]["minutes"], 1);
    assert_eq!(extra[0]["weekly"]["reset"], 4102444800u64);
    assert_eq!(extra[1]["normal_model_slug"], "model-b");
    assert!(extra[1]["session"]["minutes"].is_null());
    assert!(extra[1]["session"]["reset"].is_null());
    assert!(extra[1]["weekly"]["used"].is_null());
    assert!(!row.to_string().contains("private"));
}

#[test]
fn ordinary_credits_require_an_entitlement_and_unlimited_takes_precedence() {
    for has_credits in [true, false] {
        let mut data = rich_usage();
        data["credits"]["has_credits"] = json!(has_credits);
        data["credits"]["unlimited"] = json!(true);
        let (client, server) = fake("openai", vec![data, json!({})]);
        let text = report_for(&client).unwrap();
        server.join().unwrap();
        assert_eq!(text.contains("Credits: unlimited\n"), has_credits);
        assert_eq!(text.matches("Credits: ").count(), usize::from(has_credits));
        assert!(!text.contains("12.50"));
    }
}

#[test]
fn compact_usage_distinguishes_empty_missing_and_saved_windows() {
    let mut account = sample("anthropic");
    let rows = |a: &AccountUsage| render_account_usage(a, false);
    assert_eq!(
        rows(&account),
        ["anthropic subscription · Work", "usage unknown"]
    );
    account.loading();
    assert_eq!(rows(&account)[1], "loading…");
    account.failed();
    assert_eq!(rows(&account)[1], "unavailable");
    let row = usage::parse(
        &json!({"seven_day":{"utilization":0},"plan":"unknown"}),
        false,
    );
    let mut account = sample("anthropic").with_row(&row);
    assert_eq!(
        rows(&account),
        ["anthropic subscription · Work", "Weekly · 0% used"]
    );
    account.failed();
    assert_eq!(
        rows(&account),
        [
            "anthropic subscription · Work",
            "Last usage (stale)",
            "Weekly · 0% used"
        ]
    );
}

#[test]
fn usage_rows_floor_percentages_without_changing_json() {
    let account = sample("openai").with_row(&json!({
        "at": now(),
        "session": {"used": 0.03},
        "weekly": {"used": 99.9},
        "additional": [{"name": "Fast", "session": {"used": 99.999}}]
    }));
    assert_eq!(
        render_account_usage(&account, false),
        [
            "openai subscription · Work",
            "Primary · 0% used",
            "Secondary · 99% used",
            "Fast primary · 99% used",
        ]
    );
    let json = account.json();
    assert_eq!(json["windows"][0]["usedPercent"], 0.03);
    assert_eq!(json["windows"][1]["usedPercent"], 99.9);
}

#[test]
fn chatgpt_names_windows_by_length_even_when_reversed() {
    let data = json!({
        "rate_limit": {
            "primary_window":{"used_percent":2,"limit_window_seconds":604800},
            "secondary_window":{"used_percent":0,"limit_window_seconds":18000}
        },
        "code_review_rate_limit":{"primary_window":{"used_percent":100},"limit_reached":true},
        "additional_rate_limits":[{"limit_name":"Fast","primary":{"used_percent":15,"limit_window_seconds":7200},
            "secondary":{"used_percent":25,"limit_window_seconds":172800}}, {"limit_name":"Empty"}],
        "credits":{"has_credits":true,"balance":"1.25"}
    });
    let account = sample("openai").with_row(&usage::parse(&data, true));
    assert_eq!(
        render_account_usage(&account, false),
        [
            "openai subscription · Work",
            "Weekly · 2% used",
            "5 hour · 0% used",
            "Code review primary · 100% used",
            "Fast 2 hour · 15% used",
            "Fast 2 day · 25% used",
            "Limit reached.",
            "Credits: 1.25",
        ]
    );
}

#[cfg(test)]
fn credits() -> Value {
    json!({"available_count":2,"credits":[
        {"id":"private-one","status":"available","reset_type":"codex_rate_limits","granted_at":"2025-01-01T00:00:00Z"},
        {"id":"private-two","status":"available","reset_type":"codex_rate_limits","expires_at":"2100-01-01T00:00:00Z"}]})
}

#[cfg(test)]
fn second(report: &str) -> &str {
    report
        .lines()
        .filter_map(|line| line.strip_prefix("choice "))
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
}

#[test]
fn missing_antigravity_summary_keeps_exhaustion_until_a_new_reading() {
    let mut windows = AntigravityWindows {
        session: Some((0.75, None)),
        weekly: Some((0.0, Some("2100-01-01T00:00:00Z".into()))),
        ..Default::default()
    };
    let (row, _) = antigravity_snapshot(None, &windows);
    assert!(usage::fresh(&row));
    assert_eq!(row["session"]["used"], 25.0);
    assert_eq!(row["weekly"]["reset"], 4102444800u64);
    windows.weekly = None;
    let (partial, stale_summary) = antigravity_snapshot(Some(&row), &windows);
    assert!(stale_summary);
    assert!(!usage::fresh(&partial));
    assert_eq!(partial["exhausted"], true);
    assert_eq!(partial["weekly"]["used"], 100.0);
    windows.weekly = Some((0.5, None));
    let (recovered, _) = antigravity_snapshot(Some(&partial), &windows);
    assert!(usage::fresh(&recovered));
    assert_eq!(recovered["exhausted"], false);
}

#[cfg(test)]
fn antigravity_summary() -> Value {
    json!({"groups": [
        {"displayName": "Gemini Models", "buckets": [
            {"window": "weekly", "remainingFraction": 0.75, "resetTime": "2100-01-02T00:00:00Z"},
            {"window": "5h", "remainingFraction": 0.96, "resetTime": "2100-01-01T00:00:00Z"}
        ]},
        {"id": "Claude and GPT models", "buckets": [
            {"window": "weekly", "remaining": {"remainingFraction": 0.0, "resetTime": "2100-01-02T00:00:00Z"}},
            {"window": "5h", "remaining": {"remainingFraction": 0.0, "resetTime": "2100-01-01T00:00:00Z"}}
        ]}
    ]})
}

#[test]
fn antigravity_reads_both_windows_of_the_target_group() {
    let root = Scratch::new("plan-groups");
    let path = root.0.join("plan.json");
    let mut summary = antigravity_summary();
    summary["groups"].as_array_mut().unwrap().push(json!({
        "displayName":"Other models","buckets":[{"window":"weekly"}]
    }));
    let mut windows = quota_summary(&summary);
    for model in ["gemini-pro", "gpt-5", "Claude-test", "other-1"] {
        windows.models.insert(model.into(), (0.5, None));
    }
    let (row, _) = antigravity_snapshot(None, &windows);
    assert!(row.get("models").is_none());
    let account = sample("antigravity").with_row(&row);
    let session = date(Some(4102444800));
    let week = date(Some(4102531200));
    assert_eq!(
        render_account_usage(&account, false),
        [
            "antigravity subscription · Work",
            &format!("Claude and GPT models 5 hour · 100% used · resets {session}"),
            &format!("Claude and GPT models weekly · 100% used · resets {week}"),
            &format!("Gemini Models 5 hour · 4% used · resets {session}"),
            &format!("Gemini Models weekly · 25% used · resets {week}"),
            "Limit reached.",
        ]
    );
    windows.models.insert("mini-1".into(), (0.85, None));
    windows.models.insert("tab_flash".into(), (0.5, None));
    let (other, _) = antigravity_snapshot(None, &windows);
    let other = sample("antigravity").with_row(&other);
    assert_eq!(
        render_account_usage(&other, true),
        render_account_usage(&account, false)
    );
    assert_eq!(other.json(), account.json());
    fs::write(&path, row.to_string()).unwrap();
    let session_reset = Some(UNIX_EPOCH + Duration::from_secs(4102444800));
    let weekly_reset = Some(UNIX_EPOCH + Duration::from_secs(4102531200));
    for model in ["claude-opus-5-5-medium", "gpt-5", "GPT-5"] {
        let quota = read_antigravity_snapshot(&path, model).unwrap();
        assert!(quota.exhausted && !quota.stale);
        assert_eq!(quota.session.unwrap().remaining, Some(0.0));
        assert_eq!(quota.session.unwrap().reset_at, session_reset);
        assert_eq!(quota.weekly.unwrap().remaining, Some(0.0));
        assert_eq!(quota.overall.reset_at, weekly_reset);
    }
    let gemini = read_antigravity_snapshot(&path, "gemini-pro").unwrap();
    assert!(!gemini.exhausted && !gemini.stale);
    assert_eq!(gemini.session.unwrap().remaining, Some(0.96));
    assert_eq!(gemini.weekly.unwrap().remaining, Some(0.75));
    assert_eq!(gemini.overall.remaining, Some(0.75));
    assert_eq!(gemini.overall.reset_at, weekly_reset);

    for model in ["unknown-model", "mini-1", "model-1", "", "-pro"] {
        let other = read_antigravity_snapshot(&path, model).unwrap();
        assert!(other.exhausted, "{model}");
        assert_eq!(other.overall.reset_at, session_reset);
    }
}

#[test]
fn antigravity_group_percentages_preserve_whole_limits() {
    let windows = quota_summary(&json!({"groups": [{"id": "Group", "buckets": [
        {"window": "5h", "remainingFraction": 0.9},
        {"window": "weekly", "remainingFraction": 0.001}
    ]}]}));
    let (row, _) = antigravity_snapshot(None, &windows);
    let account = sample("antigravity").with_row(&row);
    assert_eq!(
        render_account_usage(&account, false),
        [
            "antigravity subscription · Work",
            "Group 5 hour · 10% used",
            "Group weekly · 99% used",
        ]
    );
}

#[test]
fn antigravity_ambiguous_family_uses_account_windows() {
    let root = Scratch::new("plan-ambiguous");
    let path = root.0.join("plan.json");
    let summary = json!({"quotaSummary": {"groups": [
        {"id": "Gemini Pro", "buckets": [{"window": "weekly", "remainingFraction": 0.0}]},
        {"id": "Gemini-Flash", "buckets": [
            {"window": "5h", "remainingFraction": 0.9},
            {"window": "weekly", "enabled": false, "remainingFraction": 0.0},
            {"window": "daily", "remainingFraction": 0.0}
        ]}
    ]}});
    let windows = quota_summary(&summary);
    let (row, _) = antigravity_snapshot(None, &windows);
    fs::write(&path, row.to_string()).unwrap();
    let quota = read_antigravity_snapshot(&path, "gemini-pro").unwrap();
    assert!(quota.exhausted);
    assert_eq!(quota.session.unwrap().remaining, Some(0.9));
    assert_eq!(quota.weekly.unwrap().remaining, Some(0.0));
    let flash = read_antigravity_snapshot(&path, "flash-1").unwrap();
    assert!(!flash.stale && !flash.exhausted && flash.weekly.is_none());
    assert_eq!(flash.overall.remaining, Some(0.9));
    assert_eq!(flash.overall.reset_at, None);
    let names: Vec<_> = row["groups"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(names, ["Gemini Pro", "Gemini-Flash"]);
}

#[test]
fn antigravity_exhaustion_needs_both_reset_times() {
    let root = Scratch::new("plan-unknown-reset");
    let path = root.0.join("plan.json");
    for bucket in [0, 1] {
        let mut summary = antigravity_summary();
        summary["groups"][1]["buckets"][bucket]["remaining"]["resetTime"] = Value::Null;
        let windows = quota_summary(&summary);
        let (row, _) = antigravity_snapshot(None, &windows);
        fs::write(&path, row.to_string()).unwrap();
        let quota = read_antigravity_snapshot(&path, "claude-opus").unwrap();
        assert!(quota.exhausted);
        assert_eq!(quota.overall.reset_at, None);
    }
}

#[test]
fn antigravity_missing_bucket_keeps_only_the_previous_weekly_window() {
    let root = Scratch::new("plan-missing-bucket");
    let path = root.0.join("plan.json");
    let mut summary = antigravity_summary();
    let windows = quota_summary(&summary);
    let (row, _) = antigravity_snapshot(None, &windows);
    summary["groups"][1]["buckets"] = json!([
        {"window": "5h", "remainingFraction": 0.9, "resetTime": "2100-01-01T02:00:00+02:00"}
    ]);
    let partial = quota_summary(&summary);
    let (cached, stale_summary) = antigravity_snapshot(Some(&row), &partial);
    assert!(!stale_summary);
    fs::write(&path, cached.to_string()).unwrap();
    let quota = read_antigravity_snapshot(&path, "claude-opus").unwrap();
    assert!(quota.stale && quota.exhausted);
    let session = quota.session.unwrap();
    assert_eq!(session.remaining, Some(0.9));
    assert_eq!(
        session.reset_at,
        Some(UNIX_EPOCH + Duration::from_secs(4102444800))
    );
    assert_eq!(quota.weekly.unwrap().remaining, Some(0.0));
    let (recovered, _) = antigravity_snapshot(Some(&cached), &windows);
    assert!(usage::fresh(&recovered));
}

#[test]
fn antigravity_discards_group_windows_after_their_reset() {
    let root = Scratch::new("plan-resets");
    let path = root.0.join("plan.json");
    let windows = quota_summary(&antigravity_summary());
    let (mut row, _) = antigravity_snapshot(None, &windows);
    row["groups"]["Claude and GPT models"]["session"]["reset"] = json!(1);
    fs::write(&path, row.to_string()).unwrap();
    let quota = read_antigravity_snapshot(&path, "claude-opus").unwrap();
    assert!(quota.session.is_none() && quota.exhausted);
    assert_eq!(quota.overall.reset_at, quota.weekly.unwrap().reset_at);

    row["groups"]["Claude and GPT models"]["weekly"]["used"] = json!(25);
    fs::write(&path, row.to_string()).unwrap();
    let quota = read_antigravity_snapshot(&path, "claude-opus").unwrap();
    assert!(quota.session.is_none() && !quota.exhausted);
    assert_eq!(quota.overall.remaining, Some(0.75));

    row["groups"]["Claude and GPT models"]["weekly"]["reset"] = json!(1);
    fs::write(&path, row.to_string()).unwrap();
    let quota = read_antigravity_snapshot(&path, "claude-opus").unwrap();
    assert!(!quota.exhausted && quota.overall.remaining.is_none());
}

#[test]
fn missing_antigravity_group_is_carried_over_without_changing_the_report() {
    let root = Scratch::new("plan-missing-group");
    let client = Client::new("antigravity", &key(), root.0.clone()).unwrap();
    let report = |summary: &Value| {
        let account =
            finish_antigravity_quota(&client, sample("antigravity"), &quota_summary(summary))
                .unwrap();
        render_account_usage(&account, false)
    };
    let full = antigravity_summary();
    let mut gemini_only = full.clone();
    gemini_only["groups"].as_array_mut().unwrap().pop();
    // The same answer is complete on first use, partial after seeing Claude.
    let expected = report(&gemini_only);
    report(&full);
    let row = usage::load(&client.path).unwrap();
    assert_eq!(report(&gemini_only), expected);
    let partial = usage::load(&client.path).unwrap();
    assert_eq!(partial["groups"], row["groups"]);
    assert_eq!(partial["exhausted"], false);
    let claude = read_antigravity_snapshot(&client.path, "claude-opus").unwrap();
    assert!(claude.stale && claude.exhausted);
    let gemini = read_antigravity_snapshot(&client.path, "gemini-pro").unwrap();
    assert!(gemini.stale);

    // Another group still has a weekly reading. Don't show a carried window as live.
    let mut missing_week = full.clone();
    missing_week["groups"][1]["buckets"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    let lines = report(&missing_week);
    assert!(!lines.iter().any(|line| line.contains("GPT models weekly")));
    assert!(read_antigravity_snapshot(&client.path, "claude-opus")
        .unwrap()
        .weekly
        .is_some());

    // A failed summary can leave fresh model data beside saved groups.
    let mut models = AntigravityWindows::default();
    models.models.insert("gemini-pro".into(), (0.5, None));
    let saved = finish_antigravity_quota(&client, sample("antigravity"), &models).unwrap();
    let lines = render_account_usage(&saved, false);
    assert!(lines.iter().any(|line| line.contains("Last usage (stale)")));
    assert!(!lines.iter().any(|line| line.contains("gemini-pro")));
    report(&full);
    assert!(usage::fresh(&usage::load(&client.path).unwrap()));
}

#[test]
fn only_antigravity_plan_stores_select_model_groups() {
    use crate::adapters::output::credentials::{Memory, Protected};
    use crate::application::chat::CredentialStore;

    // Isolate the profile without changing the environment of other tests.
    const CHILD: &str = "RYUZI_TEST_PLAN_DISPATCH";
    if std::env::var_os(CHILD).is_none() {
        let root = Scratch::new("plan-dispatch");
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", thread::current().name().unwrap()])
            .env("RYUZI_CONFIG_DIR", &root.0)
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        return;
    }

    let windows = quota_summary(&antigravity_summary());
    let (row, _) = antigravity_snapshot(None, &windows);
    let memory = Memory::default();
    let protected = Protected::open();
    // The chat's logout wrapper answers as the store it wraps.
    let revoking = crate::adapters::output::enrollment::Revoking::new(Protected::open());
    for (provider, expected) in [("antigravity", 0.75), ("openai", 0.0)] {
        let mut key = key();
        key.authorization = Some(json!({"plan_provider": provider}).into());
        let path = profile::data_dir()
            .unwrap()
            .join(scope(provider, &key).unwrap());
        fs::write(path, row.to_string()).unwrap();
        for store in [&memory as &dyn CredentialStore, &protected, &revoking] {
            let quota = store.quota(provider, &key, "gemini-pro").unwrap();
            assert_eq!(quota.overall.remaining, Some(expected));
        }
    }
}

#[test]
fn older_antigravity_snapshot_keeps_both_summary_windows() {
    let root = Scratch::new("plan-legacy");
    let path = root.0.join("plan.json");
    let row = json!({
        "at": now(), "antigravity": true, "exhausted": true,
        "session": {"used": 25}, "weekly": {"used": 100},
        "models": {"claude-opus": {"used": 0}}
    });
    fs::write(&path, row.to_string()).unwrap();
    let quota = read_antigravity_snapshot(&path, "claude-opus").unwrap();
    assert_eq!(quota.session.unwrap().remaining, Some(0.75));
    assert_eq!(quota.weekly.unwrap().remaining, Some(0.0));
    assert_eq!(quota.overall.remaining, Some(0.0));
    assert!(quota.exhausted && !quota.stale);
}

#[test]
fn claude_windows_are_scoped_and_reused_from_cache() {
    let (client, server) = fake(
        "anthropic",
        vec![
            json!({"five_hour":{"utilization":20,"resets_at":"2100-01-01T00:00:00Z"},
        "seven_day":{"utilization":37.5},"seven_day_sonnet":{"utilization":100}}),
        ],
    );
    let report = report_for(&client).unwrap();
    assert!(report.contains("20% used") && report.contains("Sonnet weekly"));
    let snapshot = read_snapshot(&client.path).unwrap();
    assert_eq!(snapshot.weekly.unwrap().remaining, Some(0.625));
    assert!(!snapshot.exhausted);
    assert_eq!(report_for(&client).unwrap(), report);
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with("GET /api/oauth/usage?cedar_ember=1 "));
}

#[test]
fn claude_usage_parses_scoped_limits_and_reset_credits() {
    let (client, server) = fake(
        "anthropic",
        vec![json!({
            "five_hour": {"utilization": 10},
            "seven_day_fable":{"utilization":33.5},"seven_day_other":{"utilization":9},
            "seven_day_haiku":{}, "extra_usage":{"is_enabled":true},
            "seven_day": {"utilization": 20},
            "limits": [
                {"kind": "weekly_scoped", "percent": 33.5,
                 "scope": {"model": {"display_name": "Fable"}},
                 "resets_at": "2100-01-01T00:00:00Z"}
            ],
            "cedar_ember": {"eligible": true, "grants": [
                {"id": "grant-a", "resets_left": 2, "paused": false},
                {"id": "grant-b", "resets_left": 1, "paused": true}
            ]}
        })],
    );
    let report = report_for(&client).unwrap();
    assert_eq!(report, format!("anthropic subscription · Work\nFable weekly · 33% used · resets {}\n5 hour · 10% used\nWeekly · 20% used\nReset credits available: 2\nExtra usage enabled.\n", date(Some(4102444800))));
    server.join().unwrap();
}

#[test]
fn claude_429_cools_down_and_falls_back_to_legacy() {
    let (client, server) = fake(
        "anthropic",
        vec![
            json!({"_status": 429, "error": "rate limited"}),
            json!({"_status": 403, "message": "private"}),
            json!({"_status": 403, "message": "private"}),
        ],
    );
    assert!(report_for(&client).is_err());
    assert!(report_for(&client).is_err());
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests[0].starts_with("GET /api/oauth/usage?cedar_ember=1 "));
    assert!(requests[1].starts_with("GET /v1/settings "));
    assert!(requests[2].starts_with("GET /v1/settings "));
    assert!(!requests[2].contains("/api/oauth/usage"));
}

#[test]
fn claude_legacy_usage_reads_the_organization_endpoint() {
    let (client, server) = fake(
        "anthropic",
        vec![
            json!({"_status": 429, "error": "rate limited"}),
            json!({"organization_id": "org-1", "plan": "max"}),
            json!({"five_hour": {"utilization": 40}, "seven_day": {"utilization": 20}}),
        ],
    );
    let report = report_for(&client).unwrap();
    assert!(report.contains("· max") && report.contains("40% used"));
    let requests = server.join().unwrap();
    assert!(requests[2].starts_with("GET /v1/organizations/org-1/usage "));
}

#[test]
fn exact_credit_once_then_refresh_for_each_outcome() {
    for (result, expected) in [
        (json!({"code":"reset","windows_reset":2}), "applied"),
        (json!({"code":"already_redeemed"}), "already redeemed"),
        (
            json!({"code":"no_credit","_status":409}),
            "No reset credits",
        ),
        (json!({"code":"nothing_to_reset"}), "Nothing to reset"),
        (Value::Null, "uncertain"),
        (json!({"_status":401,"message":"private"}), "uncertain"),
    ] {
        let (client, server) = fake(
            "openai",
            vec![
                usage(100),
                credits(),
                credits(),
                result,
                usage(10),
                json!({"available_count":0,"credits":[]}),
            ],
        );
        let report = report_for(&client).unwrap();
        assert!(
            report.contains("plus")
                && report.contains("Code review")
                && !report.contains("private")
        );
        assert!(client.redeem("", true).is_err());
        let token = second(&report);
        let results = thread::scope(|s| {
            let first = s.spawn(|| client.redeem(token, true));
            let other = client.redeem(token, true);
            [first.join().unwrap(), other]
        });
        assert!(
            results
                .iter()
                .any(|r| r.as_ref().unwrap_or_else(|e| e).contains(expected)),
            "{results:?}"
        );
        assert!(client.redeem(token, true).is_err());
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 6);
        assert!(requests[0].starts_with("GET /backend-api/wham/usage "));
        assert!(requests[2].starts_with("GET /backend-api/wham/rate-limit-reset-credits "));
        assert!(requests[3].starts_with("POST /backend-api/wham/rate-limit-reset-credits/consume "));
        let payload: Value =
            serde_json::from_str(requests[3].split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(payload["credit_id"], "private-two");
        assert!(!payload["redeem_request_id"].as_str().unwrap().is_empty());
        assert_eq!(
            read_snapshot(&client.path)
                .unwrap()
                .session
                .unwrap()
                .remaining,
            Some(0.9)
        );
        let cache = fs::read_to_string(&client.path).unwrap();
        assert!(!cache.contains("private") && !cache.contains("synthetic-access"));
    }
}

#[test]
fn changed_credit_never_falls_back_to_another() {
    let mut changed = credits();
    changed["credits"][1]["id"] = json!("replacement");
    let (client, server) = fake("openai", vec![usage(50), credits(), changed]);
    let report = report_for(&client).unwrap();
    assert!(client.redeem(second(&report), true).is_err());
    assert!(server.join().unwrap().iter().all(|r| r.starts_with("GET ")));
}

#[test]
fn unavailable_zero_and_unsupported_credits_never_offer_a_reset() {
    let mut unsupported = credits();
    unsupported["credits"][0]["reset_type"] = json!("unknown");
    unsupported["credits"][1]["expires_at"] = json!("2001-01-01T00:00:00Z");
    for details in [
        json!({"_status":404}),
        json!({"available_count":0,"credits":[]}),
        unsupported,
    ] {
        let (client, server) = fake(
            "openai",
            vec![json!({"rate_limit":{"primary_window":{}}}), details],
        );
        let report = report_for(&client).unwrap();
        assert!(
            report.contains("usage unknown")
                && !report.contains("choice ")
                && !report.contains("available: 0")
        );
        assert!(read_snapshot(&client.path).unwrap().session.is_none());
        assert_eq!(server.join().unwrap().len(), 2);
    }
}

#[test]
fn changing_account_or_revision_invalidates_the_offer() {
    let (client, server) = fake("openai", vec![usage(100), credits()]);
    let report = report_for(&client).unwrap();
    server.join().unwrap();
    for change_revision in [true, false] {
        let mut other = key();
        if change_revision {
            other.revision = Some("second".into());
        } else {
            other.account_id = Some("another".into());
        }
        let changed =
            Client::new("openai", &other, client.path.parent().unwrap().to_owned()).unwrap();
        assert_ne!(client.path, changed.path);
        assert!(read_snapshot(&changed.path).is_none());
        assert_ne!(
            client.token("nonce", &credits()["credits"][1]),
            changed.token("nonce", &credits()["credits"][1])
        );
        assert!(!second(&report).is_empty());
    }
}

#[test]
fn redemption_in_flight_keeps_replies_out_until_usage_is_read_again() {
    let (client, server) = fake(
        "openai",
        vec![
            usage(100),
            credits(),
            credits(),
            json!({"code":"reset","_peek":true}),
            json!({"_status":500}),
            usage(10),
            json!({"available_count":0,"credits":[]}),
        ],
    );
    let report = report_for(&client).unwrap();
    let applied = client.redeem(second(&report), true).unwrap();
    assert!(applied.contains("applied") && applied.contains("Last usage (stale)"));
    // The failed refresh keeps the mark.
    let kept = fs::read(&client.path).unwrap();
    let row: Value = serde_json::from_slice(&kept).unwrap();
    assert_eq!(row["redeeming"], true);
    assert_eq!(row["stale"], true);
    // Replies sent before the reset change nothing, with or without windows.
    let reading = json!({"used": 3.0, "minutes": 300, "reset": now() + 3600});
    observe_at(
        &client.path,
        "openai",
        true,
        Some(reading.clone()),
        Some(reading),
    );
    observe_at(&client.path, "openai", true, None, None);
    assert_eq!(fs::read(&client.path).unwrap(), kept);
    // A successful refresh saves a whole new row.
    report_for(&client).unwrap();
    let row = usage::load(&client.path).unwrap();
    assert!(row.get("redeeming").is_none() && usage::fresh(&row));
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 8);
    assert!(requests[3].starts_with("POST /backend-api/wham/rate-limit-reset-credits/consume "));
    // The mark is saved with `stale` before the consume request is sent.
    let marked: Value = serde_json::from_str(&requests[4]).unwrap();
    assert_eq!(marked["stale"], true);
    assert_eq!(marked["redeeming"], true);
    assert!(marked["choices"].is_null());
}

#[test]
fn replies_keep_uncarried_windows_and_clear_a_claimed_exhaustion() {
    let root = Scratch::new("plan-observe");
    let path = root.0.join("plan.json");
    let reset = now() + 3600;
    let window = |used: f64| json!({"used": used, "minutes": 300, "reset": reset});
    observe_at(
        &path,
        "openai",
        true,
        Some(window(10.0)),
        Some(window(95.0)),
    );
    observe_at(&path, "openai", true, Some(window(20.0)), None);
    let row = usage::load(&path).unwrap();
    assert_eq!(row["session"]["used"], 20.0);
    assert_eq!(row["weekly"]["used"], 95.0);
    observe_at(&path, "openai", false, None, Some(window(97.0)));
    let row = usage::load(&path).unwrap();
    assert_eq!(row["session"]["used"], 20.0);
    assert_eq!(row["weekly"]["used"], 97.0);
    assert!(read_snapshot(&path).unwrap().weekly.unwrap().saturated);
    // A refusal's full window stays through another refusal and goes with the next answer.
    observe_at(&path, "openai", false, None, Some(window(100.0)));
    observe_at(&path, "openai", false, Some(window(21.0)), None);
    assert_eq!(usage::load(&path).unwrap()["weekly"]["used"], 100.0);
    observe_at(&path, "openai", true, Some(window(22.0)), None);
    let row = usage::load(&path).unwrap();
    assert_eq!(row["session"]["used"], 22.0);
    assert!(row["weekly"].is_null());

    let claimed = json!({"at": 1, "codex": true, "exhausted": true, "stale": true,
        "choices": ["offer"], "session": {"used": 100, "reset": reset},
        "weekly": {"used": 40, "reset": reset}});
    fs::write(&path, claimed.to_string()).unwrap();
    // A refusal without windows changes nothing.
    observe_at(&path, "openai", false, None, None);
    assert_eq!(fs::read_to_string(&path).unwrap(), claimed.to_string());
    observe_at(&path, "openai", true, None, None);
    let mut expected = claimed.clone();
    expected.as_object_mut().unwrap().remove("exhausted");
    expected["session"] = Value::Null;
    assert_eq!(usage::load(&path).unwrap(), expected);

    let full = json!({"at": 1, "codex": true, "exhausted": false,
        "session": {"used": 30}, "weekly": {"used": 100.0, "reset": reset}});
    fs::write(&path, full.to_string()).unwrap();
    observe_at(&path, "openai", true, None, None);
    assert_eq!(
        usage::load(&path).unwrap(),
        json!({"at": 1, "codex": true, "session": {"used": 30}, "weekly": null})
    );

    // A row that claims no exhaustion is not written.
    let calm = json!({"at": 1, "codex": true, "exhausted": false,
        "session": {"used": 30}, "weekly": {"used": 99.5}});
    fs::write(&path, calm.to_string()).unwrap();
    observe_at(&path, "openai", true, None, None);
    assert_eq!(fs::read_to_string(&path).unwrap(), calm.to_string());
    let missing = root.0.join("missing.json");
    observe_at(&missing, "openai", true, None, None);
    assert!(!missing.exists());
}

#[test]
fn claude_replies_keep_the_claude_row_and_its_labels() {
    let root = Scratch::new("plan-claude-observe");
    let path = root.0.join("plan.json");
    let reset = now() + 3600;
    let window = |used: f64| json!({"used": used, "reset": reset});
    let usage_reply = json!({"five_hour": {"utilization": 20, "resets_at": reset},
        "seven_day": {"utilization": 40}});
    let row = usage::parse(&usage_reply, false);
    fs::write(&path, row.to_string()).unwrap();
    observe_at(&path, "anthropic", true, Some(window(25.0)), None);
    let row = usage::load(&path).unwrap();
    assert_eq!(row["codex"], false);
    assert_eq!(row["session"], window(25.0));
    assert_eq!(row["weekly"]["used"], 40.0);
    let text = body(&sample("anthropic").with_row(&row));
    assert!(text.starts_with("5 hour · 25% used"), "{text}");
    assert!(text.contains("\nWeekly · 40% used"), "{text}");
    // A refusal's full window exhausts the account until the next answer.
    observe_at(&path, "anthropic", false, Some(window(100.0)), None);
    let snapshot = read_snapshot(&path).unwrap();
    assert!(snapshot.exhausted && !snapshot.stale);
    observe_at(&path, "anthropic", true, None, None);
    let row = usage::load(&path).unwrap();
    assert!(row["session"].is_null() && row["codex"] == false);
    assert!(!read_snapshot(&path).unwrap().exhausted);
}

/// An answer carrying a full window is served from extra usage: the window is saved as one the
/// answer did not carry, so the account stays assessable. A refusal's full window exhausts it
/// until that window's reset. The same for a Claude and a ChatGPT row.
#[test]
fn an_answer_at_the_limit_is_not_an_exhaustion() {
    let root = Scratch::new("plan-answer-full");
    let reset = now() + 3600;
    let week = now() + 86400;
    let window = |used: f64, reset: u64| json!({"used": used, "reset": reset});
    for provider in ["anthropic", "openai"] {
        let path = root.0.join(format!("{provider}.json"));
        observe_at(
            &path,
            provider,
            true,
            Some(window(0.0, reset)),
            Some(window(100.0, week)),
        );
        let row = usage::load(&path).unwrap();
        assert_eq!(row["codex"], provider == "openai");
        assert!(row["weekly"].is_null(), "{provider}");
        let answered = read_snapshot(&path).unwrap();
        assert!(
            !answered.exhausted && answered.weekly.is_none(),
            "{provider}"
        );
        assert_eq!(answered.session.unwrap().remaining, Some(1.0));
        // Its plan is used up until then, which the switch between accounts reads. That it goes on
        // on extra usage is known only by the Provider's own word: the reply's, or the usage page's.
        let claim = ["", "seven_day"][usize::from(provider == "anthropic")];
        assert_eq!(extra_usage_at(&path, provider), Some((claim, week, false)));
        let saved = fs::read_to_string(&path).unwrap();
        for (member, word) in [
            ("extra_usage", json!(true)),
            ("credits", json!({"has_credits": true, "unlimited": false})),
        ] {
            let mut row: Value = serde_json::from_str(&saved).unwrap();
            row[member] = word;
            fs::write(&path, row.to_string()).unwrap();
            assert_eq!(extra_usage_at(&path, provider), Some((claim, week, true)));
        }
        fs::write(&path, &saved).unwrap();
        observe_beyond_at(&path, week);
        assert_eq!(extra_usage_at(&path, provider), Some((claim, week, true)));
        observe_at(&path, provider, false, None, Some(window(100.0, week)));
        let refused = read_snapshot(&path).unwrap();
        assert!(refused.exhausted, "{provider}");
        assert_eq!(
            refused.overall.reset_at,
            Some(UNIX_EPOCH + Duration::from_secs(week))
        );
        assert_eq!(extra_usage_at(&path, provider), None, "{provider}");
        // Also a level above the full one, which is kept as no window.
        observe_beyond_at(&path, reset);
        assert_eq!(extra_usage_at(&path, provider), Some(("", reset, true)));
        // A window just below the limit is kept as carried, and is not an exhaustion.
        observe_at(&path, provider, true, None, Some(window(99.99, week)));
        assert_eq!(usage::load(&path).unwrap()["weekly"], window(99.99, week));
        let below = read_snapshot(&path).unwrap();
        assert!(!below.exhausted && below.weekly.unwrap().remaining > Some(0.0));
    }
    let text =
        body(&sample("anthropic").with_row(&usage::load(&root.0.join("anthropic.json")).unwrap()));
    assert!(text.starts_with("5 hour · 0% used"), "{text}");

    // An answer without windows leaves a Claude row a redemption marked as it is, and writes no
    // row for an account that has none.
    let path = root.0.join("marked.json");
    let marked = json!({"at": 1, "codex": false, "stale": true, "redeeming": true,
        "session": {"used": 100.0, "reset": reset}, "weekly": null});
    fs::write(&path, marked.to_string()).unwrap();
    observe_at(&path, "anthropic", true, None, None);
    assert_eq!(fs::read_to_string(&path).unwrap(), marked.to_string());
    let missing = root.0.join("missing.json");
    observe_at(&missing, "anthropic", true, None, None);
    assert!(!missing.exists());
}

#[test]
fn an_offer_expires_by_its_own_time_and_a_burned_offer_stays_burned() {
    let reading = json!({"used": 50.0, "minutes": 300, "reset": now() + 3600});
    let (client, server) = fake("openai", vec![usage(50), credits()]);
    let report = report_for(&client).unwrap();
    let mut row = usage::load(&client.path).unwrap();
    row["at"] = json!(now() - 301);
    fs::write(&client.path, row.to_string()).unwrap();
    // A reply keeps the row fresh, but the offer keeps its own time.
    observe_at(&client.path, "openai", true, Some(reading.clone()), None);
    let row = usage::load(&client.path).unwrap();
    assert!(usage::fresh(&row) && row["choices"].is_array());
    assert_eq!(client.redeem(second(&report), true).unwrap_err(), CHANGED);
    assert_eq!(server.join().unwrap().len(), 2);

    let (client, server) = fake("openai", vec![usage(50), credits(), json!({"_status":500})]);
    let report = report_for(&client).unwrap();
    let token = second(&report);
    assert_eq!(
        client.redeem(token, true).unwrap_err(),
        "Cannot verify reset credit."
    );
    observe_at(&client.path, "openai", true, Some(reading), None);
    let row = usage::load(&client.path).unwrap();
    assert!(usage::fresh(&row) && row["choices"].is_null());
    assert_eq!(client.redeem(token, true).unwrap_err(), CHANGED);
    assert_eq!(server.join().unwrap().len(), 3);
}

#[test]
fn go_refusal_reports_a_reading_it_cannot_clear() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let scratch = Scratch::new("go-refusal");
    let mut client = Client::new("opencode-go", &key(), scratch.0.clone()).unwrap();
    client.endpoint =
        Endpoint::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    // A folder in place of the reading can be neither removed nor rewritten.
    fs::create_dir_all(client.path.join("held")).unwrap();
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut input = BufReader::new(&socket);
        let mut request = String::new();
        while !request.ends_with("\r\n\r\n") {
            assert_ne!(input.read_line(&mut request).unwrap(), 0);
        }
        write!(socket, "HTTP/1.1 401 response\r\nContent-Length: 0\r\n\r\n").unwrap();
    });
    let account = client
        .quota(AccountUsage::new("opencode-go", "home", false))
        .unwrap();
    server.join().unwrap();
    assert_eq!(
        render_account_usage(&account, false),
        [
            "OpenCode Go subscription · home",
            "unavailable",
            "OpenCode Go HTTP 401. Invalid key. Use /connect. Cannot save subscription usage.",
        ]
    );
}
