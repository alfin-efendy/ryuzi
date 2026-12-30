//! Account management for the terminal. Secrets never come from arguments.
use crate::adapters::output::credentials::{Account, Change, Protected};
use crate::adapters::output::opencode::{device, OpenCodeGo};
use crate::adapters::output::plan;
use crate::adapters::output::plan::{render_account_usage, AccountUsage};
use crate::application::chat::Credential;
use crate::application::retry::Interrupt;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal,
};
use serde_json::json;
use std::io::{self, IsTerminal, Write};

fn prompt(label: &str, secret: bool) -> Result<String, String> {
    let tty = io::stdin().is_terminal();
    if tty {
        eprint!("{label}: ");
        io::stderr().flush().map_err(|e| e.to_string())?;
    }
    let mut value = String::new();
    if tty && secret {
        terminal::enable_raw_mode().map_err(|e| e.to_string())?;
        struct Restore;
        impl Drop for Restore {
            fn drop(&mut self) {
                let _ = terminal::disable_raw_mode();
                eprintln!();
            }
        }
        let _guard = Restore;
        loop {
            let Event::Key(key) = event::read().map_err(|e| e.to_string())? else {
                continue;
            };
            if key.kind == KeyEventKind::Release {
                continue;
            }
            match key.code {
                KeyCode::Enter => break,
                KeyCode::Esc => return Err("Cancelled.".into()),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err("Cancelled.".into())
                }
                KeyCode::Char(c) if !c.is_control() => value.push(c),
                KeyCode::Backspace => {
                    value.pop();
                }
                _ => {}
            }
        }
    } else {
        io::stdin()
            .read_line(&mut value)
            .map_err(|e| e.to_string())?;
    }
    let value = value.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err("Missing or invalid input.".into());
    }
    Ok(value.to_owned())
}

/// Warn about each possible destination before dispatch, including API
/// charges only when a Combo actually has an API-key destination.
pub fn billing_warnings(
    kinds: &[crate::application::chat::Billing],
    combo: bool,
) -> Vec<&'static str> {
    use crate::application::chat::Billing;
    let mut warnings = Vec::new();
    if kinds.len() > 1 {
        warnings.push("This Combo can switch billing methods.");
    }
    if combo && kinds.contains(&Billing::ApiUsage) {
        warnings
            .push("API requests may incur charges. Subscription quota is unknown for API keys.");
    }
    for kind in kinds {
        if let Some(warning) = billing_warning(*kind) {
            warnings.push(warning);
        }
    }
    warnings
}

/// ADR 0084's warning for an OpenCode account: at login and once per Session it is active,
/// unless the user settings turn it off.
pub const GO_WARNING: &str = "OpenCode terms may restrict your account for third-party use of its CLI registration. Extra Usage can incur charges if already enabled.";

fn billing_warning(billing: crate::application::chat::Billing) -> Option<&'static str> {
    use crate::adapters::output::enrollment;
    use crate::application::chat::Billing;
    match billing {
        Billing::Claude => Some(enrollment::WARNING),
        Billing::Antigravity => Some(enrollment::ANTIGRAVITY_WARNING),
        Billing::Public => {
            Some("OpenCode Free uses public access. The service may refuse requests.")
        }
        // Go warns when the account is activated, even without a submission.
        Billing::ApiUsage | Billing::Codex | Billing::OpenCodeGo | Billing::Mixed => None,
    }
}

#[test]
fn billing_warnings_cover_subscription_risk_and_mixed_charges() {
    use crate::application::chat::Billing;
    assert!(billing_warning(Billing::Antigravity)
        .unwrap()
        .contains("Antigravity"));
    assert!(billing_warnings(&[Billing::ApiUsage], false).is_empty());
    let warnings = billing_warnings(
        &[Billing::ApiUsage, Billing::Claude, Billing::Antigravity],
        true,
    );
    assert_eq!(warnings.len(), 4);
    assert!(warnings[0].contains("switch billing"));
    assert!(warnings[1].contains("charges"));
    assert_eq!(warnings[2], billing_warning(Billing::Claude).unwrap());
    assert_eq!(warnings[3], billing_warning(Billing::Antigravity).unwrap());
    assert_eq!(billing_warnings(&[Billing::Public], true).len(), 1);
    assert_eq!(billing_warnings(&[Billing::ApiUsage], true), [warnings[1]]);
    let no_keys = billing_warnings(&[Billing::Codex, Billing::Public], true);
    assert!(no_keys.iter().any(|text| text.contains("switch billing")));
    assert!(no_keys.iter().all(|text| !text.contains("API")));
}

pub fn list(provider: &str) -> Result<String, String> {
    let rows = Protected::open().accounts(provider).map_err(|e| e.0)?;
    if rows.is_empty() {
        return Ok(format!("{provider}: no saved accounts.\n"));
    }
    Ok(rows
        .iter()
        .map(|row| {
            format!(
                "{} {}  {}  {}  {}\n",
                if row.default { "*" } else { " " },
                row.label,
                provider,
                row.method,
                row.id
            )
        })
        .collect())
}

pub const CLAUDE_ACCESS:&str = "Claude subscription OAuth is unavailable without a Ryuzi registration. API keys use separate billing.";
pub const ANTIGRAVITY_NO_KEY: &str =
    "Antigravity does not accept API keys. No account was changed.";
pub const ANTIGRAVITY_ACCESS: &str =
    "Antigravity sign-in uses the oauth method. Run ryuzi auth login antigravity --method oauth.";

pub fn run(args: &[String]) -> Result<String, String> {
    let stop = &Interrupt::default();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    if words == ["setup"] {
        let p = prompt(
            "Provider (anthropic/openai/antigravity/opencode-free/opencode-go)",
            false,
        )?;
        match p.as_str() {
            "opencode-free" => return Ok("OpenCode Free uses public access. Requests may be refused. Run ryuzi auth models opencode-free to see available free models.\n".into()),
            _ => check_provider(&p).map_err(|_| "Unknown provider.")?,
        }
        let rows = Protected::open().accounts(&p).map_err(|e| e.0)?;
        if !rows.is_empty() {
            eprint!("{}", list(&p)?);
            match prompt(
                "Select an existing label or type + to add an account",
                false,
            )?
            .as_str()
            {
                "+" => {}
                label => return run(&["use".into(), p, label.into()]),
            }
        }
        let method = if p == "anthropic" && crate::adapters::output::enrollment::available(&p) {
            prompt(
                "Sign-in method (oauth for Claude, api_key for API billing)",
                false,
            )?
        } else if p == "openai" {
            prompt(
                "Sign-in method (oauth or codex for Codex subscription, api_key for API billing)",
                false,
            )?
        } else if p == "antigravity" {
            "oauth".into()
        } else {
            "api_key".into()
        };
        let label = prompt("Account label", false)?;
        return run(&[
            "login".into(),
            p,
            "--account".into(),
            label,
            "--method".into(),
            method,
        ]);
    }
    let [op, p, rest @ ..] = words.as_slice() else {
        return Err("Specify a provider.".into());
    };
    if *op == "models" {
        if rest.iter().any(|s| matches!(*s, "--test" | "--test-all")) {
            eprintln!("Testing models on {p} sends a sample prompt and may incur charges.");
        }
        return crate::adapters::output::catalog::run(p, rest);
    }
    if *op == "test" {
        let mut args = vec!["--connection"];
        args.extend_from_slice(rest);
        return crate::adapters::output::catalog::run(p, &args);
    }
    check_provider(p)?;
    let mut store = Protected::open();
    let key;
    let change = match (*op, rest) {
        ("accounts", []) => return list(p),
        ("use", [label]) => Change::Use(label),
        ("rename", [label, new]) => Change::Rename(label, new),
        ("move", [label, dir @ ("up" | "down")]) => Change::Move(label, *dir == "up"),
        ("logout", ["--account", label]) => {
            let warning = crate::adapters::output::enrollment::logout(&mut store, p, label)?;
            if let Some(warning) = warning {
                eprintln!("{warning}");
            }
            return list(p);
        }
        ("login", opts) => {
            let mut label = None;
            let mut method = None;
            let mut replace = false;
            let mut manual = false;
            const USAGE:&str="Usage: ryuzi auth login PROVIDER [--account LABEL] [--method api_key|oauth|codex] [--replace] [--no-browser]";
            let mut it = opts.iter().copied();
            while let Some(flag) = it.next() {
                match flag {
                    "--account" if label.is_none() => {
                        label = Some(it.next().ok_or("Missing account label.")?)
                    }
                    "--method" if method.is_none() => {
                        method = Some(it.next().ok_or("Missing sign-in method.")?)
                    }
                    "--replace" if !replace => replace = true,
                    "--no-browser" if !manual => manual = true,
                    _ => return Err(USAGE.into()),
                }
            }
            if *p == "antigravity" && matches!(method, None | Some("api_key")) {
                return Err(ANTIGRAVITY_NO_KEY.into());
            }
            let label = label.unwrap_or("default");
            if manual && !matches!(method, Some("oauth" | "codex")) {
                return Err("--no-browser requires browser sign-in.".into());
            }
            crate::adapters::output::credentials::label_ok(label).map_err(|e| e.0)?;
            if !replace
                && store
                    .accounts(p)
                    .map_err(|e| e.0)?
                    .iter()
                    .any(|a| a.label == label)
            {
                return Err("Account already exists. Use --replace to update its sign-in.".into());
            }
            key = match method.unwrap_or("api_key") {
                "api_key" => Credential::api_key(prompt("API key (hidden)", true)?),
                "oauth" | "codex"
                    if matches!(
                        (*p, method),
                        ("anthropic", Some("oauth"))
                            | ("openai", Some("oauth" | "codex"))
                            | ("antigravity", Some("oauth"))
                    ) =>
                {
                    if *p == "anthropic" {
                        eprintln!("{}", crate::adapters::output::enrollment::WARNING);
                    }
                    if *p == "antigravity" {
                        eprintln!(
                            "{}",
                            crate::adapters::output::enrollment::ANTIGRAVITY_WARNING
                        );
                    }
                    // A pasted code on a terminal is read without echo, as a key is.
                    let data =
                        crate::adapters::output::enrollment::login(p, manual, stop, &mut |url| {
                            println!("{url}");
                            io::stdout()
                                .flush()
                                .map_err(|_| "Cannot display sign-in URL.")?;
                            prompt("Paste the code shown after sign-in (hidden)", true)
                        })?;
                    Credential::oauth(data, None).map_err(|e| e.0)?
                }
                _ => {
                    return Err(
                        "This sign-in method is unavailable. No account was changed.".into(),
                    )
                }
            };
            Change::Add(label, &key, replace)
        }
        _ => {
            return Err(
                "Invalid account command. Use ryuzi auth accounts PROVIDER to list accounts."
                    .into(),
            )
        }
    };
    store.change(p, change).map_err(|e| e.0)?;
    list(p)
}

fn check_provider(provider: &str) -> Result<(), String> {
    match provider {
        "anthropic" | "openai" | "antigravity" | "opencode-go" => Ok(()),
        "opencode-free" => Err("OpenCode Free does not use a saved account.".into()),
        _ => Err(format!("Unknown provider: {provider}")),
    }
}

pub(super) fn subscriptions(provider: &str, mut accounts: Vec<Account>) -> Vec<Account> {
    accounts.retain(|account| has_usage(provider, account.method));
    accounts.sort_by(|a, b| a.label.cmp(&b.label));
    accounts
}

pub(super) fn has_usage(provider: &str, method: &str) -> bool {
    method == "plan" || (provider == "opencode-go" && method == "api_key")
}

pub(super) fn read_usage(
    store: &Protected,
    account: AccountUsage,
    saved: &Credential,
    stop: &Interrupt,
    fetch: impl FnOnce(AccountUsage, &Credential, &Interrupt) -> Result<AccountUsage, String>,
) -> Result<AccountUsage, String> {
    let provider = account.provider.as_str();
    if provider == OpenCodeGo::ID && saved.method() == "api_key" {
        return fetch(account, saved, stop);
    }
    // Renewal can sign out this revision while the tab shows its cached windows.
    let signed_out = || {
        provider == OpenCodeGo::ID
            && saved.account_id.as_deref().is_some_and(|id| {
                store.by_id(provider, id).is_ok_and(|current| {
                    current.revision == saved.revision && device::reconnect(&current)
                })
            })
    };
    match store.plan_key(provider, saved, stop) {
        Ok(key) => fetch(account, &key, stop),
        Err(_) if signed_out() => Ok(account.refused(device::RECONNECT.into())),
        Err(error) => Err(error),
    }
}

pub(super) fn codex_key(
    store: &Protected,
    label: &str,
    stop: &Interrupt,
) -> Result<Credential, String> {
    let saved = store.named("openai", label).map_err(|e| e.0)?;
    if !saved.is_plan() {
        return Err("A Codex subscription grant is required. No credit was spent.".into());
    }
    let key = store.plan_key("openai", &saved, stop)?;
    if stop.is_set() {
        return Err("Cancelled.".into());
    }
    Ok(key)
}

// Ryuzi's own usage command. Keep provider diagnostics out of the account list.
pub fn usage(args: &[String]) -> Result<(String, u8), String> {
    usage_with(
        args,
        &Protected::open(),
        plan::fetch,
        plan::cached,
        |key, choice| plan::redeem(key, choice, true),
    )
}

pub(crate) fn usage_with(
    args: &[String],
    store: &Protected,
    fetch: impl Fn(AccountUsage, &Credential, &Interrupt) -> Result<AccountUsage, String>,
    cached: impl Fn(AccountUsage, &Credential) -> Option<AccountUsage>,
    redeem: impl Fn(&Credential, &str) -> Result<String, String>,
) -> Result<(String, u8), String> {
    let stop = &Interrupt::default();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let words = words.as_slice();
    if let ["reset-credit", p, "--account", label, rest @ ..] = words {
        check_provider(p)?;
        if let ["--confirm", choice] = rest {
            if *p != "openai" {
                return Err("Reset credits require a Codex subscription.".into());
            }
            let key = codex_key(store, label, stop)?;
            let report = redeem(&key, choice)?;
            return Ok((format!("Codex account {label}\n{report}"), 0));
        }
        let row = store
            .accounts(p)
            .map_err(|e| e.0)?
            .into_iter()
            .find(|r| r.label == *label)
            .ok_or("Unknown account.")?;
        if *p == "openai" && rest == ["--open"] {
            if row.method != "oauth" && row.method != "plan" {
                return Err("Usage settings require a Codex subscription account.".into());
            }
            crate::adapters::output::loopback::browser("https://chatgpt.com/settings/usage")?;
            return Ok((format!("Opened ChatGPT usage settings. Check the browser account and workspace for {label}. Review and confirm any available reset there. Ryuzi did not spend a credit.\n"), 0));
        }
        if !rest.is_empty() {
            return Err(
                "Invalid account command. Use ryuzi auth accounts PROVIDER to list accounts."
                    .into(),
            );
        }
        if row.method == "oauth" {
            return Err(format!("Direct redemption is unavailable. No credit was spent. To review available resets for {label}, append --open or visit https://chatgpt.com/settings/usage and confirm the account and workspace."));
        }
        if !has_usage(p, row.method) {
            return Err(
                "API key accounts do not expose subscription quota or reset credits.".into(),
            );
        }
        if *p != "openai" {
            return Err("Reset credits require a Codex subscription.".into());
        }
        let key = codex_key(store, label, stop)?;
        let usage = fetch(AccountUsage::new(p, label, row.default), &key, stop)?;
        let report = render_account_usage(&usage, true).join("\n");
        return Ok((format!("{report}\n\nNo credit was spent. To redeem one listed reset for {label}, append --confirm CHOICE to this command.\n"), 0));
    }

    let (words, json) = match words {
        ["--json", rest @ ..] | [rest @ .., "--json"] => (rest, true),
        _ => (words, false),
    };
    let mut selected = Vec::new();
    match words {
        [] => {
            for provider in ["anthropic", "openai", "antigravity", "opencode-go"] {
                let rows = subscriptions(provider, store.accounts(provider).map_err(|e| e.0)?);
                selected.extend(rows.into_iter().map(|row| (provider, row)));
            }
        }
        [p, "--account", label] => {
            check_provider(p)?;
            let account = store
                .accounts(p)
                .map_err(|e| e.0)?
                .into_iter()
                .find(|a| a.label == *label)
                .ok_or("Unknown account.")?;
            selected.push((*p, account));
        }
        _ => return Err("Usage: ryuzi usage [PROVIDER --account LABEL] [--json]".into()),
    }
    let mut reports = Vec::new();
    let mut objects = Vec::new();
    let mut success = false;
    for (p, account) in selected {
        let mut usage = AccountUsage::new(p, &account.label, account.default);
        match store.by_id(p, &account.id) {
            Ok(saved) if !has_usage(p, account.method) => {
                success = true;
                if !json {
                    reports.push(crate::adapters::output::quota::report(
                        p,
                        &account.label,
                        &saved,
                    ));
                    continue;
                }
            }
            Ok(saved) => match read_usage(store, usage.clone(), &saved, stop, &fetch) {
                Ok(fresh) => {
                    success |= !fresh.is_failed();
                    usage = fresh;
                }
                Err(_) => {
                    if !json {
                        usage = cached(usage.clone(), &saved).unwrap_or(usage);
                    }
                    usage.failed();
                }
            },
            Err(_) => usage.failed(),
        }
        if json {
            objects.push(usage.json());
        } else {
            reports.push(render_account_usage(&usage, true).join("\n") + "\n");
        }
    }
    let text = if json {
        format!("{}\n", json!(objects))
    } else if reports.is_empty() {
        "No signed-in subscription accounts.\n".into()
    } else {
        reports.join("\n")
    };
    Ok((text, u8::from(!success)))
}

#[cfg(all(test, windows))]
#[test]
fn usage_reports_and_resets_only_the_selected_subscription() {
    use crate::adapters::output::{credentials::Dpapi, profile::tests::Scratch};
    use std::cell::Cell;

    let scratch = Scratch::new("usage-accounts");
    let mut store = Protected::at(Some(scratch.0.join("credentials.json")), Dpapi);
    for label in ["Work.B", "Home"] {
        let grant = Credential::oauth(
            json!({
                "plan_provider": "openai",
                "client_id": "app_EMoamEEZ73f0CkXaXp7hrann",
                "scope": "openid profile email offline_access",
                "expires_at": u64::MAX,
                "access_token": format!("synthetic-{label}"),
                "refresh_token": "synthetic-refresh",
            }),
            None,
        )
        .unwrap();
        store
            .change("openai", Change::Add(label, &grant, false))
            .unwrap();
    }
    let spent = Cell::new(0);
    let failed = Cell::new(false);
    let example = |mut account: AccountUsage| {
        account.choices.push(plan::ResetCredit {
            choice: "offer".into(),
            granted: None,
            expires: None,
        });
        account.with_row(&json!({
            "at": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs(),
            "session":{"used":25}, "weekly":{"used":37.5,"reset":4102444800u64}
        }))
    };
    let run = |args: &[&str]| {
        let args: Vec<_> = args.iter().map(|s| s.to_string()).collect();
        usage_with(
            &args,
            &store,
            |account, key, stop| {
                assert_eq!(account.provider, "openai");
                assert!(!stop.is_set());
                if key.secret() == "synthetic-Home" || failed.get() {
                    return Err("private error".into());
                }
                Ok(example(account))
            },
            |_, _| None,
            |key, choice| {
                assert!(key.secret() == "synthetic-Work.B");
                assert_eq!(choice, "offer");
                spent.set(spent.get() + 1);
                Ok("Reset credit applied.\n".into())
            },
        )
        .unwrap()
    };
    let (single, status) = run(&["openai", "--account", "Work.B"]);
    assert_eq!(status, 0);
    assert_eq!(
        single,
        render_account_usage(&example(AccountUsage::new("openai", "Work.B", true)), true)
            .join("\n")
            + "\n"
    );
    assert_eq!(
        run(&[]),
        (
            format!("openai subscription · Home\nunavailable\n\n{single}"),
            0
        )
    );
    let expected = json!({"provider":"openai","label":"Work.B","active":true,"windows":[
        {"name":"Codex primary","usedPercent":25.0,"remainingPercent":75.0,"resetsAt":null},
        {"name":"Codex secondary","usedPercent":37.5,"remainingPercent":62.5,"resetsAt":"2100-01-01T00:00:00Z"}
    ]});
    let parse = |args: &[&str]| serde_json::from_str::<serde_json::Value>(&run(args).0).unwrap();
    assert_eq!(
        parse(&["--json"]),
        json!([
            {"provider":"openai","label":"Home","active":false,"windows":[]}, expected
        ])
    );
    assert_eq!(
        parse(&["openai", "--account", "Work.B", "--json"]),
        json!([expected])
    );
    let list = run(&["reset-credit", "openai", "--account", "Work.B"]);
    assert_eq!(list, (format!("{single}\nNo credit was spent. To redeem one listed reset for Work.B, append --confirm CHOICE to this command.\n"), 0));
    assert_eq!(spent.get(), 0);
    assert_eq!(
        run(&[
            "reset-credit",
            "openai",
            "--account",
            "Work.B",
            "--confirm",
            "offer"
        ]),
        (
            "Codex account Work.B\nReset credit applied.\n".to_owned(),
            0
        )
    );
    assert_eq!(spent.get(), 1);
    failed.set(true);
    assert_eq!(run(&[]).1, 1);
    assert_eq!(run(&["--json"]).1, 1);
}

#[cfg(all(test, windows))]
#[test]
fn codex_usage_only_falls_back_in_text_and_preserves_failure_status() {
    use crate::adapters::output::plan::tests::{rich_usage, UsageClient};
    use crate::adapters::output::{credentials::Dpapi, profile::tests::Scratch};
    use serde_json::Value;

    let scratch = Scratch::new("usage-fallback");
    let mut store = Protected::at(Some(scratch.0.join("credentials.json")), Dpapi);
    let grant = Credential::oauth(
        json!({
            "plan_provider": "openai",
            "client_id": "app_EMoamEEZ73f0CkXaXp7hrann",
            "scope": "openid profile email offline_access",
            "expires_at": u64::MAX,
            "access_token": "synthetic-access",
            "refresh_token": "synthetic-refresh",
        }),
        None,
    )
    .unwrap();
    store
        .change("openai", Change::Add("Work", &grant, false))
        .unwrap();
    let failure = json!({"_status": 503, "message": "private"});
    let (client, server) = UsageClient::new(vec![
        failure.clone(),
        rich_usage(),
        json!({}),
        rich_usage(),
        json!({}),
        failure.clone(),
        failure,
    ]);
    let run = |args: &[String]| {
        usage_with(
            args,
            &store,
            |account, _, _| client.quota(account),
            |account, _| client.cached(account),
            |_, _| unreachable!(),
        )
        .unwrap()
    };
    let (first, status) = run(&[]);
    assert_eq!(status, 1);
    assert!(first.ends_with("\nunavailable\n"));
    let (fresh, status) = run(&[]);
    assert_eq!(status, 0);
    let json = || {
        let (text, status) = run(&["--json".into()]);
        (serde_json::from_str::<Value>(&text).unwrap(), status)
    };
    let (mut expected, status) = json();
    assert_eq!(status, 0);
    assert_eq!(
        expected,
        json!([{"provider":"openai","label":"Work","active":true,"windows":[
            {"name":"Codex primary","usedPercent":25.0,"remainingPercent":75.0,"resetsAt":"2100-01-01T00:00:00Z"},
            {"name":"Codex secondary","usedPercent":50.0,"remainingPercent":50.0,"resetsAt":"2100-01-02T00:00:00Z"}
        ]}])
    );
    let (stale, status) = run(&[]);
    assert_eq!(status, 1);
    assert!(stale.contains("Last usage (stale)\n5 hour"));
    for line in fresh
        .lines()
        .filter(|s| s.contains("% used") || s.starts_with("Credits: "))
    {
        assert!(stale.contains(line));
    }
    assert!(stale.contains("Deep review") && stale.contains("Credits: 12.50"));
    assert!(!stale.contains("private") && !stale.contains("unavailable"));
    expected[0]["windows"] = json!([]);
    assert_eq!(json(), (expected, 1));
    server.join().unwrap();
}

#[cfg(all(test, windows))]
#[test]
fn go_key_reset_credit_names_the_codex_requirement() {
    use crate::adapters::output::{credentials::Dpapi, profile::tests::Scratch};

    let scratch = Scratch::new("usage-go-credit");
    let mut store = Protected::at(Some(scratch.0.join("credentials.json")), Dpapi);
    store
        .change(
            "opencode-go",
            Change::Add("home", &Credential::api_key("test-go-key-0001"), false),
        )
        .unwrap();
    let args: Vec<_> = ["reset-credit", "opencode-go", "--account", "home"]
        .map(String::from)
        .into();
    let refusal = usage_with(
        &args,
        &store,
        |_, _, _| unreachable!(),
        |_, _| None,
        |_, _| unreachable!(),
    );
    assert_eq!(
        refusal.unwrap_err(),
        "Reset credits require a Codex subscription."
    );
}
