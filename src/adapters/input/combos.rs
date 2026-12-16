//! Only the user's settings file can define destinations for a Combo.
use crate::adapters::output::{credentials::Protected, profile, settings};
use crate::application::{
    chat::Credential,
    combo::{parse_combos, Combo},
};
use serde_json::json;
use std::{collections::BTreeMap, fs, io, path::PathBuf};

fn path() -> Result<PathBuf, String> {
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

pub fn resolve(name: &str) -> Result<(Combo, Vec<Credential>), String> {
    let combo = read()?
        .remove(name)
        .ok_or_else(|| format!("Unknown Combo: {name}"))?;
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
    Ok((combo, keys))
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
            "combo::{}  {}  {} targets\n",
            combo.name,
            combo.strategy.as_str(),
            combo.targets.len()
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
    const USAGE:&str="Usage: ryuzi combo list | set NAME STRATEGY PROVIDER:LABEL:MODEL[@WEIGHT] ... | delete NAME";
    let (name, value) = match args.as_slice() {
        [] | ["list"] => return list(),
        ["delete", name] => (*name, None),
        ["set", name, strategy, targets @ ..] if !targets.is_empty() => {
            let rows = targets
                .iter()
                .map(|t| target(t))
                .collect::<Result<Vec<_>, _>>()?;
            (*name, Some(json!({"strategy":strategy,"targets":rows})))
        }
        _ => return Err(USAGE.into()),
    };
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
    {
        return Err("Invalid Combo name.".into());
    }
    let file = path()?;
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut result = Ok(());
    profile::update_object(&file, |saved| {
        let mut choices = saved.get("combos").cloned().unwrap_or(json!({}));
        let Some(rows) = choices.as_object_mut() else {
            result = Err("Invalid combos in user settings.".to_string());
            return;
        };
        match value {
            Some(v) => {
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
    result?;
    list()
}
