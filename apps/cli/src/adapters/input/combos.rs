//! Only the user's settings file can define destinations for a Combo.
use crate::adapters::output::{credentials::Protected, profile, settings};
use crate::application::{
    chat::Credential,
    combo::{parse_combos, Combo},
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, io, path::PathBuf};

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_FILE: std::cell::OnceCell<PathBuf> = const { std::cell::OnceCell::new() };
}

fn path() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(file) = TEST_FILE.with(|file| file.get().cloned()) {
        return Ok(file);
    }
    settings::user_settings_file().ok_or("No user settings folder.".into())
}
pub(super) fn read() -> Result<BTreeMap<String, Combo>, String> {
    let settings = match fs::read(path()?) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(e.to_string()),
    };
    parse_combos(&settings).map_err(|e| e.to_string())
}

fn named(name: &str) -> Result<Combo, String> {
    read()?
        .remove(name)
        .ok_or_else(|| format!("Unknown Combo: {name}"))
}

pub fn resolve(name: &str) -> Result<(Combo, Vec<Credential>), String> {
    with_credentials(named(name)?)
}

pub fn resolve_for_print(
    name: &str,
    limits: &super::cli::TurnOptions,
) -> Result<(Combo, Vec<Credential>), String> {
    let combo = named(name)?;
    if limits.fallback.is_some() || limits.effort.is_some() {
        // The run's effort override follows one Provider and Model across accounts.
        let first = &combo.targets[0];
        if first.provider == "opencode-free"
            || combo
                .targets
                .iter()
                .any(|target| target.provider != first.provider || target.model != first.model)
        {
            return Err(super::selection::FALLBACK_ROUTE.into());
        }
        if limits.fallback.is_some() {
            return Err("Cannot apply --fallback-model to this route.".into());
        }
    }
    with_credentials(combo)
}

fn with_credentials(combo: Combo) -> Result<(Combo, Vec<Credential>), String> {
    let keys = credentials(&combo)?;
    Ok((combo, keys))
}

pub(super) fn credentials(combo: &Combo) -> Result<Vec<Credential>, String> {
    let store = Protected::open();
    let mut keys = Vec::new();
    for t in &combo.targets {
        if t.provider == "opencode-free" && t.account.is_none() {
            keys.push(Credential::api_key("public"));
            continue;
        }
        if !matches!(t.provider.as_str(), "anthropic" | "openai" | "antigravity") {
            return Err(format!("Unavailable Combo provider: {}", t.provider));
        }
        let id = t
            .account
            .as_deref()
            .ok_or("Choose a saved account for each target.")?;
        keys.push(store.by_id(&t.provider, id).map_err(|e| e.0)?);
    }
    Ok(keys)
}

fn list() -> Result<String, String> {
    let combos = read()?;
    if combos.is_empty() {
        return Ok(
            "No Combos. Use ryuzi combo set NAME STRATEGY PROVIDER:LABEL:MODEL ...\n".into(),
        );
    }
    let mut output = String::new();
    let store = Protected::open();
    for combo in combos.values() {
        output.push_str(&format!(
            "combo::{}  {}  {} targets{}\n",
            combo.name,
            combo.strategy.as_str(),
            combo.targets.len(),
            if combo.continue_turn {
                "  continue-turn"
            } else {
                ""
            }
        ));
        for t in &combo.targets {
            let label = match t.account.as_deref() {
                None if t.provider == "opencode-free" => "public".into(),
                Some(id) => store
                    .accounts(&t.provider)
                    .map_err(|e| e.0)?
                    .into_iter()
                    .find(|a| a.id == id)
                    .map_or_else(|| "[missing account]".into(), |a| a.label),
                _ => "[missing account]".into(),
            };
            output.push_str(&format!(
                "  {}:{}:{}@{}\n",
                t.provider, label, t.model, t.weight
            ));
        }
    }
    Ok(output)
}

fn target(spec: &str) -> Result<serde_json::Value, String> {
    let mut parts = spec.splitn(3, ':');
    let provider = parts.next().unwrap_or_default();
    let label = parts.next().ok_or("Expected PROVIDER:LABEL:MODEL")?;
    let model = parts.next().ok_or("Expected PROVIDER:LABEL:MODEL")?;
    let (model, weight) = match model.rsplit_once('@') {
        Some((id, w)) => (
            id,
            w.parse::<u64>()
                .map_err(|_| "Expected a positive integer after @")?,
        ),
        None => (model, 1),
    };
    if provider == "opencode-free" && label == "public" {
        return Ok(json!({"provider":provider,"model":model,"weight":weight}));
    }
    if !matches!(provider, "anthropic" | "openai" | "antigravity") {
        return Err("Choose anthropic, openai, antigravity or opencode-free:public.".into());
    }
    let account = Protected::open()
        .accounts(provider)
        .map_err(|e| e.0)?
        .into_iter()
        .find(|a| a.label == label)
        .ok_or_else(|| format!("Unknown account {provider} {label}."))?;
    if account.id == "default" {
        return Err(format!(
            "Run ryuzi auth use {provider} default to migrate the saved account first."
        ));
    }
    Ok(json!({"provider":provider,"model":model,"account":account.id,"weight":weight}))
}

pub fn run(words: &[String]) -> Result<String, String> {
    let args: Vec<_> = words.iter().map(String::as_str).collect();
    const USAGE:&str="Usage: ryuzi combo list | set NAME STRATEGY [--continue-turn] PROVIDER:LABEL:MODEL[@WEIGHT] ... | delete NAME";
    let (name, value) = match args.as_slice() {
        [] | ["list"] => return list(),
        ["delete", name] => (*name, None),
        ["set", name, strategy, rest @ ..] => {
            let (continue_turn, targets) = match rest {
                ["--continue-turn", targets @ ..] => (true, targets),
                targets => (false, targets),
            };
            if targets.is_empty() {
                return Err(USAGE.into());
            }
            let rows = targets
                .iter()
                .map(|t| target(t))
                .collect::<Result<Vec<_>, _>>()?;
            let mut value = json!({"strategy":strategy,"targets":rows});
            if continue_turn {
                value["continueTurn"] = json!(true);
            }
            (*name, Some(value))
        }
        _ => return Err(USAGE.into()),
    };
    write(name, value, Mode::Upsert)?;
    list()
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

pub(super) enum Stale {
    Gone,
    Changed,
}

impl Stale {
    pub fn check(original: &Combo, saved: &BTreeMap<String, Combo>) -> Option<Self> {
        match saved.get(&original.name) {
            None => Some(Self::Gone),
            Some(current) if current != original => Some(Self::Changed),
            _ => None,
        }
    }
}

pub(super) fn save(combo: &Combo, original: Option<&Combo>) -> Result<Option<Stale>, String> {
    let targets: Vec<_> = combo
        .targets
        .iter()
        .map(|t| {
            let mut row = json!({"provider":t.provider,"model":t.model,"weight":t.weight});
            if let Some(id) = &t.account {
                row["account"] = json!(id);
            }
            row
        })
        .collect();
    let mut value = json!({"strategy":combo.strategy.as_str(),"targets":targets});
    if combo.continue_turn {
        value["continueTurn"] = json!(true);
    }
    write(&combo.name, Some(value), Mode::Draft(original))
}

pub(super) fn delete(original: &Combo) -> Result<Option<Stale>, String> {
    write(&original.name, None, Mode::Draft(Some(original)))
}

enum Mode<'a> {
    Upsert,
    Draft(Option<&'a Combo>),
}

fn write(name: &str, value: Option<Value>, mode: Mode<'_>) -> Result<Option<Stale>, String> {
    if !valid_name(name) {
        return Err("Invalid Combo name.".into());
    }
    let file = path()?;
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut result = Ok(None);
    profile::update_object(&file, |saved| {
        let mut choices = saved.get("combos").cloned().unwrap_or(json!({}));
        if let Mode::Draft(Some(original)) = mode {
            let current = match parse_combos(&json!({"combos":choices})) {
                Ok(current) => current,
                Err(e) => {
                    result = Err(e.to_string());
                    return;
                }
            };
            if let Some(stale) = Stale::check(original, &current) {
                result = Ok(Some(stale));
                return;
            }
        }
        let Some(rows) = choices.as_object_mut() else {
            result = Err("Invalid combos in user settings.".to_string());
            return;
        };
        match value {
            Some(v) => {
                if let Mode::Draft(original) = mode {
                    if let Some(old) = original {
                        rows.remove(&old.name);
                    }
                    if rows.contains_key(name) {
                        result = Err("Name already taken.".into());
                        return;
                    }
                }
                rows.insert(name.to_owned(), v);
            }
            None => {
                if rows.remove(name).is_none() {
                    result = Err(format!("Unknown Combo: {name}"));
                    return;
                }
            }
        }
        if let Err(e) = parse_combos(&json!({"combos":choices})) {
            result = Err(e.to_string());
            return;
        }
        saved.insert("combos".into(), choices);
    })
    .map_err(|e| e.to_string())?;
    result
}
