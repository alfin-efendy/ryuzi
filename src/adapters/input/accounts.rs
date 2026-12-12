//! Account management for the terminal. Secrets never come from arguments.
use crate::adapters::output::credentials::{Change, Protected};
use crate::application::chat::Credential;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal,
};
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
pub const ANTIGRAVITY_ACCESS: &str =
    "Antigravity OAuth is unavailable for Ryuzi. Google requires the official Antigravity runtime.";

pub fn run(args: &[String]) -> Result<String, String> {
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    if words == ["setup"] {
        let p = prompt(
            "Provider (anthropic/openai/antigravity/opencode-free)",
            false,
        )?;
        match p.as_str() {
            "opencode-free" => return Ok("OpenCode Free uses public access. Requests may be refused. Run ryuzi auth models opencode-free to see available free models.\n".into()),
            "antigravity" => return run(&["login".into(),p]),
            "anthropic"|"openai"=>{},
            _=>return Err("Unknown provider.".into())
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
                "Sign-in method (oauth for ChatGPT, codex for registered Codex, api_key for API billing)",
                false,
            )?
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
    match *p {
        "anthropic" | "openai" => {}
        "antigravity" => return Err(ANTIGRAVITY_ACCESS.into()),
        "opencode-free" => return Err("OpenCode Free does not use a saved account.".into()),
        _ => return Err(format!("Unknown provider: {p}")),
    }
    let mut store = Protected::open();
    let key;
    let change = match (*op, rest) {
        ("accounts", []) => return list(p),
        ("use", [label]) => Change::Use(label),
        ("rename", [label, new]) => Change::Rename(label, new),
        ("move", [label, dir @ ("up" | "down")]) => Change::Move(label, *dir == "up"),
        ("logout", ["--account", label]) => Change::Delete(label),
        ("logout", ["--account", label, "--revoke"]) if *p == "openai" => {
            let credential = store.named(p, label).map_err(|e| e.0)?;
            if credential.is_plan() {
                return Err(
                    "This grant only supports local logout. No account was changed.".into(),
                );
            }
            let authorization = credential
                .authorization
                .as_deref()
                .ok_or("Remote revocation requires a ChatGPT sign-in. No account was changed.")?;
            store
                .change(p, Change::DeleteMatching(label, &credential))
                .map_err(|e| e.0)?;
            return match crate::adapters::output::chatgpt::revoke(authorization) {
                Ok(())=>Ok(format!("Disconnected {label} locally and revoked its ChatGPT session.\n")),
                Err(_)=>Err(format!("Disconnected {label} locally. Remote revocation was not confirmed. Disconnect Ryuzi in ChatGPT settings.")),
            };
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
            if *p == "anthropic"
                && method == Some("oauth")
                && !crate::adapters::output::enrollment::available(p)
            {
                return Err(CLAUDE_ACCESS.into());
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
                        ("anthropic", Some("oauth")) | ("openai", Some("codex"))
                    ) =>
                {
                    if *p == "anthropic" {
                        eprintln!("{}", crate::adapters::output::enrollment::WARNING);
                    }
                    let data = crate::adapters::output::enrollment::login(p, manual, &|| false)?;
                    Credential::oauth(data, None).map_err(|e| e.0)?
                }
                "oauth" if *p == "openai" => {
                    let previous = if replace
                        && store
                            .accounts(p)
                            .map_err(|e| e.0)?
                            .iter()
                            .any(|a| a.label == label && a.method == "oauth")
                    {
                        Some(store.named(p, label).map_err(|e| e.0)?)
                    } else {
                        None
                    };
                    eprintln!("Continue with ChatGPT in your browser. Requests use your selected ChatGPT plan.");
                    let data = crate::adapters::output::chatgpt::login(
                        previous.as_ref().and_then(|c| c.authorization.as_deref()),
                        manual,
                    )?;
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
        ("quota" | "reset-credit", ["--account", label, "--open"]) if *p == "openai" => {
            let rows = store.accounts(p).map_err(|e| e.0)?;
            let row = rows
                .iter()
                .find(|r| r.label == *label)
                .ok_or("Unknown account.")?;
            if row.method != "oauth" {
                return Err("Usage settings require a ChatGPT account.".into());
            }
            crate::adapters::output::chatgpt::open_usage()?;
            return Ok(format!("Opened ChatGPT usage settings. Check the browser account and workspace for {label}. Review and confirm any available reset there. Ryuzi did not spend a credit.\n"));
        }
        ("reset-credit", ["--account", label, "--confirm", choice]) if *p == "openai" => {
            let saved = store.named(p, label).map_err(|e| e.0)?;
            if !saved.is_plan() {
                return Err("A Codex subscription grant is required. No credit was spent.".into());
            }
            let key = store.plan_key(p, &saved)?;
            return crate::adapters::output::plan::redeem(&key, choice)
                .map(|report| format!("Codex account {label}\n{report}"));
        }
        ("quota", ["--account", label]) | ("reset-credit", ["--account", label]) => {
            let row = store
                .accounts(p)
                .map_err(|e| e.0)?
                .into_iter()
                .find(|a| a.label == *label)
                .ok_or("Unknown account.")?;
            if row.method == "plan" {
                if *op == "reset-credit" && *p != "openai" {
                    return Err("Reset credits require a Codex subscription.".into());
                }
                let saved = store.named(p, label).map_err(|e| e.0)?;
                let key = store.plan_key(p, &saved)?;
                let report = crate::adapters::output::plan::quota(p, &key)?;
                let help = if *op == "reset-credit" {
                    format!("\nNo credit was spent. To redeem one listed reset for {label}, append --confirm CHOICE to this command.\n")
                } else {
                    String::new()
                };
                return Ok(format!("{p} subscription · {label}\n{report}{help}"));
            }
            if *op == "quota" {
                let key = store.named(p, label).map_err(|e| e.0)?;
                return Ok(crate::adapters::output::quota::report(p, label, &key));
            }
            if row.method == "oauth" {
                return Err(format!("Direct redemption is unavailable. No credit was spent. To review available resets for {label}, append --open or visit https://chatgpt.com/settings/usage and confirm the account and workspace."));
            }
            return Err(
                "API key accounts do not expose subscription quota or reset credits.".into(),
            );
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
