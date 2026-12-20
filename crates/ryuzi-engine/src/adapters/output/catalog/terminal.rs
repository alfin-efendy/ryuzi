//! Test-only catalog handoff for the terminal proof (ADR 0084).
use super::super::credentials::Memory;
use super::*;

/// Keep the order of the public page, including when the first ID sorts last.
/// As in Client::listing, contradictory declarations disqualify the ID.
pub fn free_models(port: Option<u16>) -> Result<Vec<(String, String)>, String> {
    let endpoint = match port {
        Some(port) => Endpoint::parse(&format!("http://127.0.0.1:{port}/zen/v1")).unwrap(),
        None => Provider::Zen.endpoint(&env_value)?,
    };
    let key = Credential::api_key(opencode::PUBLIC_KEY);
    let page =
        Client::new(Provider::Zen, &endpoint, &key)?.model_page(Provider::Zen.models_path())?;
    let mut order = Vec::new();
    let mut unique = BTreeMap::new();
    for row in page["data"].as_array().unwrap() {
        if let Some(id) = row["id"].as_str().filter(|s| valid_id(s)) {
            let wire = zen_format(row);
            let old = unique.entry(id).or_insert_with(|| {
                order.push(id);
                wire
            });
            if *old != wire {
                *old = None;
            }
        }
    }
    Ok(order
        .into_iter()
        .filter_map(|id| Some((id.to_owned(), unique[id]?.name().to_owned())))
        .collect())
}

/// The same vetted public metadata as the picker cache, without writing a cache.
/// This keeps the selected format and price snapshot stable across processes.
pub fn go_row(model: &go::Model) -> Value {
    cache::go_row(model)
}

pub(super) fn store(effort: &Effort) -> Option<Memory> {
    if env::var_os("RYUZI_TEST_FREE_MODELS").is_some() {
        return Some(Memory::default());
    }
    let rows = env::var("RYUZI_TEST_GO_MODELS").ok()?;
    const KEY: &str = "RYUZI_LIVE_OPENCODE_GO_KEY";
    let key = env::var(KEY).unwrap_or_default();
    // Before the shell starts any hook, tool server or tool.
    env::remove_var(KEY);
    let rows: Vec<Value> = serde_json::from_str(&rows).expect("terminal Go catalog");
    effort.refresh_go(rows.iter().filter_map(go::model).collect());
    let memory = Memory::default();
    Some(if key.trim().is_empty() {
        memory
    } else {
        memory.with("opencode-go", Credential::api_key(&key))
    })
}
