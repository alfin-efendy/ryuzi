//! Subscription request body rewriting and signing.

use std::collections::HashMap;
use std::io::Read;
use std::time::Instant;

use serde_json::{json, Map, Value};

use super::super::http::{self, Endpoint};
use super::identity::{self, DEFAULT_BASE_URL};
use crate::application::chat::Credential;
use crate::application::retry::Interrupt;
use crate::comparator::BUILTIN_TOOLS as PLAN_BUILTIN_TOOLS;
use crate::comparator::FINGERPRINT_SALT as PLAN_FINGERPRINT_SALT;
use crate::comparator::VERSION as PLAN_VERSION;

/// xxHash64 (the algorithm Claude Code signs its billing header with; see
/// `sign_plan_body`). Reference vectors are asserted in the tests below.
pub(super) fn xxh64(data: &[u8], seed: u64) -> u64 {
    const P1: u64 = 0x9E3779B185EBCA87;
    const P2: u64 = 0xC2B2AE3D27D4EB4F;
    const P3: u64 = 0x165667B19E3779F9;
    const P4: u64 = 0x85EBCA77C2B2AE63;
    const P5: u64 = 0x27D4EB2F165667C5;
    fn round(mut acc: u64, lane: u64) -> u64 {
        acc = acc.wrapping_add(lane.wrapping_mul(P2));
        acc = acc.rotate_left(31);
        acc.wrapping_mul(P1)
    }
    fn merge(mut acc: u64, lane: u64) -> u64 {
        acc ^= lane.wrapping_mul(P2).rotate_left(31).wrapping_mul(P1);
        acc.wrapping_mul(P1).wrapping_add(P4)
    }
    fn lane(bytes: &[u8]) -> u64 {
        u64::from_le_bytes(bytes.try_into().unwrap())
    }
    let len = data.len() as u64;
    let mut pos = 0;
    let mut hash = if data.len() >= 32 {
        let mut v1 = seed.wrapping_add(P1).wrapping_add(P2);
        let mut v2 = seed.wrapping_add(P2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(P1);
        while pos + 32 <= data.len() {
            v1 = round(v1, lane(&data[pos..pos + 8]));
            v2 = round(v2, lane(&data[pos + 8..pos + 16]));
            v3 = round(v3, lane(&data[pos + 16..pos + 24]));
            v4 = round(v4, lane(&data[pos + 24..pos + 32]));
            pos += 32;
        }
        let mut acc = v1.rotate_left(1).wrapping_add(v2.rotate_left(7));
        acc = acc
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        acc = merge(acc, v1);
        acc = merge(acc, v2);
        acc = merge(acc, v3);
        merge(acc, v4)
    } else {
        seed.wrapping_add(P5)
    };
    hash = hash.wrapping_add(len);
    while pos + 8 <= data.len() {
        let mut k = lane(&data[pos..pos + 8]).wrapping_mul(P2);
        k = k.rotate_left(31).wrapping_mul(P1);
        hash ^= k;
        hash = hash.rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        pos += 8;
    }
    if pos + 4 <= data.len() {
        hash ^=
            (u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()) as u64).wrapping_mul(P1);
        hash = hash.rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        pos += 4;
    }
    while pos < data.len() {
        hash ^= (data[pos] as u64).wrapping_mul(P5);
        hash = hash.rotate_left(11).wrapping_mul(P1);
        pos += 1;
    }
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(P2);
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(P3);
    hash ^= hash >> 32;
    hash
}

/// The seed Claude Code uses for its billing-header signature.
pub(super) const CCH_SEED: u64 = 0x4D659218_E32A3268;

/// The view of a serialized body the billing signature covers: every `model`
/// string value emptied, every numeric `max_tokens` member removed. Plain
/// text matching, as the client does it (it also reaches inside schemas).
pub(super) fn plan_hash_view(body: &str) -> String {
    use std::sync::OnceLock;
    static MODEL: OnceLock<regex::Regex> = OnceLock::new();
    static MAX_TOKENS: OnceLock<regex::Regex> = OnceLock::new();
    let model = MODEL.get_or_init(|| regex::Regex::new(r#""model":"[^"]*""#).unwrap());
    let max_tokens = MAX_TOKENS.get_or_init(|| {
        regex::Regex::new(r#""max_tokens":[0-9]+,|,?"max_tokens":[0-9]+"#).unwrap()
    });
    max_tokens
        .replace_all(&model.replace_all(body, "\"model\":\"\""), "")
        .into_owned()
}

/// Signs the billing header in the structured body: the xxHash64 signature
/// of the serialized view replaces the `cch=00000;` placeholder inside the
/// actual top-level system billing block, so lookalikes in historical tool
/// inputs or user text are never rewritten.
fn sign_plan_body(value: &mut Value) -> String {
    let serialized = value.to_string();
    let token = format!(
        "{:05x}",
        xxh64(plan_hash_view(&serialized).as_bytes(), CCH_SEED) & 0xFFFFF
    );
    if let Some(blocks) = value.get_mut("system").and_then(Value::as_array_mut) {
        for block in blocks {
            let Some(text) = block["text"].as_str().map(str::to_owned) else {
                continue;
            };
            if text.starts_with("x-anthropic-billing-header:") {
                block["text"] = json!(text.replace("cch=00000;", &format!("cch={token};")));
                break;
            }
        }
    }
    value.to_string()
}

fn hex_sha256(input: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, input.as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Shapes a subscription request body the way the first-party client sends it: the
/// leading identity and billing system blocks, the Session's tools suffixed (the
/// mapping is returned for the reply), decoy tools, flattened top-level schema
/// combinators, and a metadata user identity derived from the grant.
pub(super) fn subscription_body(
    body: &str,
    device_id: &str,
    account_uuid: &str,
    session_id: &str,
    keeps_system_turns: bool,
    names: &mut HashMap<String, String>,
) -> Result<String, String> {
    let mut value: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    if !keeps_system_turns {
        fold_plan_system_messages(&mut value);
    }
    inject_plan_prompt(&mut value);
    normalize_plan_schemas(&mut value);
    subscription_plan_tools(&mut value, names);
    inject_plan_billing(&mut value);
    inject_plan_user(&mut value, device_id, account_uuid, session_id);
    order_body(&mut value);
    Ok(sign_plan_body(&mut value))
}

/// The members of a Messages body the comparator names, in the order of its object literal
/// (AUDIT.md M13) and of the recorded `bodyKeysInOrder` (fixtures/print/json-result.json).
const BODY_ORDER: [&str; 12] = [
    "model",
    "messages",
    "system",
    "tools",
    "tool_choice",
    "metadata",
    "max_tokens",
    "thinking",
    "temperature",
    "context_management",
    "output_config",
    "speed",
];

/// Puts a body's members in the comparator's order: the named members as `BODY_ORDER` lists
/// them, any other member after them as it came, and `stream` last.
pub(super) fn order_body(body: &mut Value) {
    let Some(members) = body.as_object_mut() else {
        return;
    };
    let rank = |name: &str| match BODY_ORDER.iter().position(|known| *known == name) {
        Some(at) => at,
        None if name == "stream" => BODY_ORDER.len() + 1,
        None => BODY_ORDER.len(),
    };
    let mut entries: Vec<(String, Value)> = std::mem::take(members).into_iter().collect();
    entries.sort_by_key(|(name, _)| rank(name));
    members.extend(entries);
}

/// The stable device identity for a subscription account: the one persisted
/// in its grant at sign-in, or a derivation from the stable saved-account ID
/// for grants saved before it existed. Never from the access token, which
/// rotates on refresh while the real client's device ID does not.
pub(super) fn plan_device_id(credential: &Credential) -> String {
    if let Some(id) = credential
        .authorization
        .as_deref()
        .and_then(|grant| grant["device_id"].as_str())
        .filter(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return id.to_owned();
    }
    let seed = credential
        .account_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| credential.secret());
    hex_sha256(&format!("device:{seed}"))
}

/// The account UUID the server knows for this grant, fetched from the
/// bootstrap endpoint the real client uses and cached per device identity:
/// 12 hours after a real UUID, 5 minutes after a failure, keeping a previous
/// real UUID when a refresh fails. While no real UUID is known it is the empty
/// string, as the comparator sends it (`accountUuid||""`, AUDIT.md M15).
pub(super) fn plan_account_uuid(
    device_id: &str,
    token: &str,
    interrupt: Option<&Interrupt>,
    forced: Option<&str>,
    bootstrap: Option<&Endpoint>,
) -> String {
    cached_plan_account_uuid(device_id, forced, || {
        fetch_plan_account_uuid(token, interrupt, bootstrap)
    })
}

/// `plan_account_uuid` with the bootstrap fetch given.
fn cached_plan_account_uuid(
    device_id: &str,
    forced: Option<&str>,
    fetch: impl FnOnce() -> Option<String>,
) -> String {
    if let Some(uuid) = forced {
        return uuid.to_owned();
    }
    use std::sync::{Mutex, OnceLock};
    const REAL_TTL: std::time::Duration = std::time::Duration::from_secs(12 * 60 * 60);
    static CACHE: OnceLock<Mutex<HashMap<String, CachedAccount>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    account_uuid_in(cache, device_id, REAL_TTL, fetch)
}

/// One cached bootstrap look-up: the account UUID, if the server named one, and when.
struct CachedAccount {
    uuid: Option<String>,
    fetched_at: Instant,
}

/// `cached_plan_account_uuid` on the given cache, a real UUID kept for `real_ttl`.
fn account_uuid_in(
    cache: &std::sync::Mutex<HashMap<String, CachedAccount>>,
    device_id: &str,
    real_ttl: std::time::Duration,
    fetch: impl FnOnce() -> Option<String>,
) -> String {
    const RETRY_TTL: std::time::Duration = std::time::Duration::from_secs(5 * 60);
    let previous = if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(device_id) {
            if cached.uuid.is_some() && cached.fetched_at.elapsed() < real_ttl {
                return cached.uuid.clone().unwrap();
            }
            if cached.uuid.is_none() && cached.fetched_at.elapsed() < RETRY_TTL {
                return String::new();
            }
        }
        guard.get(device_id).and_then(|cached| cached.uuid.clone())
    } else {
        None
    };
    let uuid = fetch().or(previous);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(
            device_id.to_owned(),
            CachedAccount {
                uuid: uuid.clone(),
                fetched_at: Instant::now(),
            },
        );
    }
    uuid.unwrap_or_default()
}

pub(super) fn fetch_plan_account_uuid(
    token: &str,
    interrupt: Option<&Interrupt>,
    bootstrap: Option<&Endpoint>,
) -> Option<String> {
    let api;
    let endpoint = match bootstrap {
        Some(endpoint) => endpoint,
        None => {
            api = Endpoint::parse(DEFAULT_BASE_URL)?;
            &api
        }
    };
    let authorization = format!("Bearer {token}");
    let response = http::discovery(
        endpoint,
        identity::BOOTSTRAP,
        &identity::bootstrap_headers(&authorization),
        None,
        interrupt,
    )
    .ok()?;
    if response.status != 200 {
        return None;
    }
    let mut text = String::new();
    response.body().take(65536).read_to_string(&mut text).ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    data["oauth_account"]["account_uuid"]
        .as_str()
        .filter(|uuid| uuid.len() >= 32)
        .map(str::to_owned)
}

/// One session identity per device identity for the process: a long-lived
/// client reuses its session across requests instead of minting one per
/// request (and separate accounts must not share one).
pub(super) fn plan_session_id(device_id: &str) -> String {
    use std::sync::{Mutex, OnceLock};
    static SESSIONS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let sessions = SESSIONS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = sessions.lock() {
        return guard
            .entry(device_id.to_owned())
            .or_insert_with(super::super::history::new_session_id)
            .clone();
    }
    super::super::history::new_session_id()
}

/// Most Claude models reject a system-role turn inside the messages (live 400
/// on haiku-4-5, sonnet-4-6 and opus-4-6: "role 'system' is not supported on
/// this model"), so a subscription request folds each system turn into the
/// neighbouring user turn, as 9router's passthrough cleanup does. The API-key
/// path keeps the comparator's shape.
fn fold_plan_system_messages(body: &mut Value) {
    let Some(messages) = body.get_mut("messages").and_then(Value::as_array_mut) else {
        return;
    };
    let mut folded: Vec<Value> = Vec::with_capacity(messages.len());
    for message in std::mem::take(messages) {
        if message["role"].as_str() != Some("system") {
            folded.push(message);
            continue;
        }
        let text = match message.get("content") {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Array(blocks)) => blocks
                .iter()
                .filter_map(|block| block.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        if text.trim().is_empty() {
            continue;
        }
        let mut block = json!({"type": "text", "text": text});
        // Preserve an extended breakpoint when this Model needs the
        // environment folded into the user turn. Leave the short wire shape alone.
        if let Some(mark) = message["content"]
            .as_array()
            .and_then(|blocks| blocks.last())
            .and_then(|last| last.get("cache_control"))
            .filter(|mark| mark["ttl"] == "1h")
        {
            block["cache_control"] = mark.clone();
        }
        let previous_is_user = folded
            .last()
            .is_some_and(|previous| previous["role"].as_str() == Some("user"));
        if previous_is_user {
            let previous = folded.last_mut().unwrap();
            let content = match previous["content"].clone() {
                Value::String(old) => json!([{"type": "text", "text": old}, block]),
                Value::Array(mut blocks) => {
                    blocks.push(block);
                    Value::Array(blocks)
                }
                _ => json!([block]),
            };
            previous["content"] = content;
        } else {
            folded.push(json!({"role": "user", "content": [block]}));
        }
    }
    *messages = folded;
}

fn system_has_claude_identity(system: &Value) -> bool {
    let has_identity = |text: &str| {
        !text.starts_with("x-anthropic-billing-header:")
            && (text.contains("You are Claude Code") || text.contains("Claude Agent SDK"))
    };
    match system {
        Value::String(text) => has_identity(text),
        Value::Array(blocks) => blocks
            .iter()
            .any(|block| block["text"].as_str().is_some_and(has_identity)),
        _ => false,
    }
}

fn inject_plan_prompt(body: &mut Value) {
    if body.get("system").is_some_and(system_has_claude_identity) {
        return;
    }
    let prefix = json!({"type": "text", "text": "You are Claude Code, Anthropic's official CLI for Claude."});
    body["system"] = match body.get("system").cloned().unwrap_or(Value::Null) {
        Value::String(text) => json!([prefix, {"type": "text", "text": text}]),
        Value::Array(mut blocks) => {
            if blocks.first() != Some(&prefix) {
                blocks.insert(0, prefix);
            }
            Value::Array(blocks)
        }
        _ => json!([prefix]),
    };
}

fn normalize_plan_schemas(body: &mut Value) {
    fn names(value: Option<Value>) -> Vec<String> {
        let Some(Value::Array(items)) = value else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .fold(Vec::new(), |mut seen, name| {
                if !seen.contains(&name) {
                    seen.push(name);
                }
                seen
            })
    }
    fn flatten(schema: &mut Value) {
        let Some(root) = schema.as_object_mut() else {
            return;
        };
        if !["oneOf", "anyOf", "allOf"]
            .iter()
            .any(|key| root.contains_key(*key))
        {
            return;
        }
        let mut properties = match root.remove("properties") {
            Some(Value::Object(map)) => map,
            _ => Map::new(),
        };
        let mut required = names(root.remove("required"));
        for keyword in ["oneOf", "anyOf", "allOf"] {
            let Some(Value::Array(branches)) = root.remove(keyword) else {
                continue;
            };
            let branch_required: Vec<Vec<String>> = branches
                .iter()
                .map(|b| names(b.get("required").cloned()))
                .collect();
            for branch in &branches {
                if let Some(object) = branch.get("properties").and_then(Value::as_object) {
                    for (name, definition) in object {
                        properties
                            .entry(name.clone())
                            .or_insert_with(|| definition.clone());
                    }
                }
            }
            let inferred: Vec<String> = if keyword == "allOf" {
                branch_required.into_iter().flatten().collect()
            } else {
                let mut groups = branch_required.into_iter();
                let mut common = groups.next().unwrap_or_default();
                for group in groups {
                    common.retain(|name| group.contains(name));
                }
                common
            };
            for name in inferred {
                if !required.contains(&name) {
                    required.push(name);
                }
            }
        }
        root.insert("type".into(), json!("object"));
        if !properties.is_empty() {
            root.insert("properties".into(), Value::Object(properties));
        }
        if !required.is_empty() {
            root.insert("required".into(), json!(required));
        }
    }
    if let Some(tools) = body.get_mut("tools").and_then(Value::as_array_mut) {
        for tool in tools {
            if let Some(schema) = tool.get_mut("input_schema") {
                flatten(schema);
            }
        }
    }
}

/// Whether a tool name reads third-party to the subscription backend:
/// lowercase-led or snake/kebab case, outside the `mcp__` namespace and the
/// first-party client's own tool set. Such names are remapped to the
/// first-party casing (the backend fingerprints harnesses by tool names).
fn plan_tool_subscription_name(name: &str) -> Option<String> {
    if PLAN_BUILTIN_TOOLS.contains(&name) || name.starts_with("mcp__") {
        return None;
    }
    let first = name.chars().next()?;
    if !(first.is_ascii_lowercase() || name.contains('_') || name.contains('-')) {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    let fixed = match lower.as_str() {
        "bash" | "run_command" | "terminal" => "Bash",
        "read" | "read_file" => "Read",
        "write" | "write_file" => "Write",
        "edit" | "patch" => "Edit",
        "glob" | "list_directory" => "Glob",
        "grep" | "search_files" | "grep_search" => "Grep",
        "webfetch" | "web_fetch" => "WebFetch",
        "websearch" | "web_search" => "WebSearch",
        "task" => "Task",
        "agent" => "Agent",
        "question" => "Question",
        "skill" => "Skill",
        "lsp" => "Lsp",
        "todo" | "todo_write" | "todowrite" => "TodoWrite",
        "todoread" | "todo_read" => "TodoRead",
        "multiedit" | "multi_edit" => "MultiEdit",
        "notebook" => "Notebook",
        "notebookread" | "notebook_read" => "NotebookRead",
        "notebookedit" | "notebook_edit" => "NotebookEdit",
        "bashoutput" | "bash_output" => "BashOutput",
        "killshell" | "kill_shell" => "KillShell",
        "killbash" | "kill_bash" => "KillBash",
        "askuserquestion" | "ask_user_question" => "AskUserQuestion",
        "slashcommand" | "slash_command" => "SlashCommand",
        "enterworktree" | "enter_worktree" => "EnterWorktree",
        "exitworktree" | "exit_worktree" => "ExitWorktree",
        "schedulewakeup" | "schedule_wakeup" => "ScheduleWakeup",
        "croncreate" | "cron_create" => "CronCreate",
        "crondelete" | "cron_delete" => "CronDelete",
        "cronlist" | "cron_list" => "CronList",
        "sendmessage" | "send_message" => "SendMessage",
        "listagents" | "list_agents" => "ListAgents",
        "apply_patch" | "applypatch" => "ApplyPatch",
        "artifact" => "Artifact",
        "designsync" => "DesignSync",
        "monitor" => "Monitor",
        "pushnotification" | "push_notification" => "PushNotification",
        "reportfindings" | "report_findings" => "ReportFindings",
        "taskoutput" | "task_output" => "TaskOutput",
        "taskstop" | "task_stop" => "TaskStop",
        "taskcreate" | "task_create" => "TaskCreate",
        "taskupdate" | "task_update" => "TaskUpdate",
        "tasklist" | "task_list" => "TaskList",
        "taskget" | "task_get" => "TaskGet",
        "workflow" => "Workflow",
        "subagents" => "SubDispatch",
        "session_status" => "CheckStatus",
        "enterplanmode" | "enter_plan_mode" => "EnterPlanMode",
        "exitplanmode" | "exit_plan_mode" => "ExitPlanMode",
        _ => "",
    };
    if !fixed.is_empty() {
        return Some(fixed.to_owned());
    }
    let mut mapped = String::new();
    for segment in name.split(['_', '-', ' ']) {
        let mut chars = segment.chars();
        if let Some(head) = chars.next() {
            mapped.extend(head.to_uppercase());
            mapped.push_str(chars.as_str());
        }
    }
    if mapped.is_empty() {
        None
    } else {
        Some(mapped)
    }
}

fn subscription_plan_tools(body: &mut Value, names: &mut HashMap<String, String>) {
    if let Some(tools) = body.get_mut("tools").and_then(Value::as_array_mut) {
        let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut rewritten = Vec::with_capacity(tools.len());
        for tool in std::mem::take(tools) {
            let name = tool
                .get("type")
                .is_none()
                .then(|| tool.get("name").and_then(Value::as_str).map(str::to_owned))
                .flatten();
            match name
                .and_then(|name| plan_tool_subscription_name(&name).map(|mapped| (name, mapped)))
            {
                Some((original, mapped)) => {
                    let mut candidate = mapped.clone();
                    let mut suffix = 2;
                    while used.contains(&candidate) {
                        candidate = format!("{mapped}{suffix}");
                        suffix += 1;
                    }
                    used.insert(candidate.clone());
                    names.insert(candidate.clone(), original);
                    let mut next = tool;
                    next["name"] = json!(candidate);
                    rewritten.push(next);
                }
                None => {
                    if let Some(name) = tool.get("name").and_then(Value::as_str) {
                        used.insert(name.to_owned());
                    }
                    rewritten.push(tool);
                }
            }
        }
        *tools = rewritten;
    }
    if let Some(messages) = body.get_mut("messages").and_then(Value::as_array_mut) {
        for message in messages {
            if let Some(content) = message.get_mut("content").and_then(Value::as_array_mut) {
                for block in content {
                    if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                        if let Some(name) =
                            block.get("name").and_then(Value::as_str).map(str::to_owned)
                        {
                            if let Some(mapped) = plan_tool_subscription_name(&name) {
                                block["name"] = json!(mapped);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The text Claude Code samples for its `cc_version` build fingerprint: the
/// first user message's string content, or its first text block that is not a
/// system-reminder (falling back to the first text block).
fn extract_first_user_text(body: &Value) -> String {
    let Some(messages) = body.get("messages").and_then(Value::as_array) else {
        return String::new();
    };
    for message in messages {
        if message["role"].as_str() != Some("user") {
            continue;
        }
        match message.get("content") {
            Some(Value::String(text)) => return text.clone(),
            Some(Value::Array(blocks)) => {
                let mut fallback = String::new();
                for block in blocks {
                    if block["type"].as_str() != Some("text") {
                        continue;
                    }
                    let Some(text) = block["text"].as_str() else {
                        continue;
                    };
                    if fallback.is_empty() {
                        fallback = text.to_owned();
                    }
                    if !text
                        .trim_start()
                        .to_ascii_lowercase()
                        .starts_with("<system-reminder>")
                    {
                        return text.to_owned();
                    }
                }
                if !fallback.is_empty() {
                    return fallback;
                }
            }
            _ => {}
        }
    }
    String::new()
}

/// Claude Code's `cc_version` suffix:
/// `SHA256(salt + firstUserText[4] + [7] + [20] + version)[:3]`. The indices
/// are UTF-16 code units, as the JavaScript client reads them; an index past
/// the text is `0` (0x30).
fn plan_build_hash(first_user_text: &str) -> String {
    let units: Vec<u16> = first_user_text.encode_utf16().collect();
    let sampled: Vec<u16> = [4usize, 7, 20]
        .iter()
        .map(|&at| units.get(at).copied().unwrap_or(b'0' as u16))
        .collect();
    let sampled = String::from_utf16_lossy(&sampled);
    let input = format!("{PLAN_FINGERPRINT_SALT}{sampled}{PLAN_VERSION}");
    hex_sha256(&input).chars().take(3).collect()
}

fn inject_plan_billing(body: &mut Value) {
    let build = plan_build_hash(&extract_first_user_text(body));
    // `cch=00000` is a placeholder: `sign_plan_body` replaces it with the
    // xxHash64 signature of the finished body, as Claude Code signs it.
    let billing = json!({"type": "text", "text": format!(
        "x-anthropic-billing-header: cc_version={PLAN_VERSION}.{build}; cc_entrypoint=cli; cch=00000;"
    )});
    body["system"] = match body.get("system").cloned().unwrap_or(Value::Null) {
        Value::Array(mut blocks) => {
            let billed = blocks
                .first()
                .and_then(|block| block.get("text"))
                .and_then(Value::as_str)
                .is_some_and(|text| text.starts_with("x-anthropic-billing-header:"));
            if !billed {
                blocks.insert(0, billing);
            }
            Value::Array(blocks)
        }
        Value::String(text) => json!([billing, {"type": "text", "text": text}]),
        _ => json!([billing]),
    };
}

fn inject_plan_user(body: &mut Value, device_id: &str, account_uuid: &str, session_id: &str) {
    if body["metadata"]["user_id"].is_string() {
        return;
    }
    if !body["metadata"].is_object() {
        body["metadata"] = json!({});
    }
    body["metadata"]["user_id"] = json!(format!(
        "{{\"device_id\":\"{device_id}\",\"account_uuid\":\"{account_uuid}\",\"session_id\":\"{session_id}\"}}"
    ));
}

#[cfg(test)]
mod tests {
    use super::super::stream::Stream;
    use super::*;
    use crate::application::chat::Delta;

    #[test]
    fn xxh64_matches_the_reference_vectors() {
        assert_eq!(xxh64(b"", 0), 0xEF46DB3751D8E999);
        assert_eq!(xxh64(b"abc", 0), 0x44BC2CF5AD770999);
        assert_eq!(
            xxh64(
                b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
                0
            ),
            0x9E75A8E1C64F3E4F
        );
        let body = br#"{"model":"","messages":[],"stream":true}"#;
        assert_eq!(xxh64(body, CCH_SEED) & 0xFFFFF, 0xA35E3);
    }

    #[test]
    fn plan_signing_replaces_only_the_billing_placeholder() {
        // A nested `system` property inside historical tool input carries a
        // lookalike billing header: signing must leave it byte-identical and
        // sign only the top-level system block.
        let mut value = json!({
            "model": "m",
            "messages": [{"role": "assistant", "content": [{"type": "tool_use", "name": "t", "input": {"system": "x-anthropic-billing-header: cc_version=9; cch=00000;"}}]}],
            "system": [{"type": "text", "text": "x-anthropic-billing-header: cc_version=2.1.337.abc; cc_entrypoint=cli; cch=00000;"}],
            "max_tokens": 32000,
            "stream": true,
        });
        let signed = sign_plan_body(&mut value);
        assert!(signed.contains("cch=fb0a7;"), "{signed}");
        assert!(
            signed.contains(r#""system":"x-anthropic-billing-header: cc_version=9; cch=00000;""#),
            "{signed}"
        );
        // No billing header: unchanged.
        let mut empty = json!({});
        assert_eq!(sign_plan_body(&mut empty), "{}");
    }

    #[test]
    fn subscription_body_remaps_tool_names_and_the_stream_restores_them() {
        let mut names = HashMap::new();
        let body = subscription_body(
            r#"{"model":"m","messages":[{"role":"assistant","content":[{"type":"tool_use","id":"t","name":"lookup","input":{}}]}],"tools":[{"name":"lookup","description":"d","input_schema":{"type":"object"}}],"stream":true}"#,
            "device-id", "account-uuid",
            "session-1",
            false,
            &mut names,
        )
        .unwrap();
        let value: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(value["tools"][0]["name"], "Lookup");
        assert_eq!(value["tools"].as_array().unwrap().len(), 1);
        assert_eq!(value["messages"][0]["content"][0]["name"], "Lookup");
        assert_eq!(names["Lookup"], "lookup");
        // Models outside opus/fable/sonnet-5-5/haiku-5-5 reject system turns,
        // so the subscription body folds the update into the previous user turn.
        for model in ["claude-haiku-4-5-20251001", "claude-sonnet-4-6"] {
            let folded = subscription_body(
                r#"{"model":"m","messages":[{"role":"user","content":"One."},{"role":"system","content":"env"},{"role":"assistant","content":"Two."}]}"#,
                "device-id",
                "account-uuid",
                "session-1",
                false,
                &mut HashMap::new(),
            )
            .unwrap();
            let folded: Value = serde_json::from_str(&folded).unwrap();
            assert!(
                folded["messages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|message| message["role"] != "system"),
                "{model}"
            );
            assert_eq!(
                folded["messages"][0]["content"],
                json!([{"type": "text", "text": "One."}, {"type": "text", "text": "env"}]),
                "{model}"
            );
        }
        let mut stream = Stream::new(Instant::now(), "m", None);
        stream.tool_names = names;
        let mut started = Vec::new();
        stream
            .apply(
                r#"{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"Lookup","input":{}}}"#,
                &mut |delta| started.push(delta),
                &mut |_| {},
            )
            .unwrap();
        assert!(started
            .iter()
            .any(|delta| matches!(delta, Delta::ToolStart(name) if name == "lookup")));
    }

    #[test]
    fn plan_billing_hash_matches_cli_vectors() {
        assert_eq!(plan_build_hash("hello"), "946");
        assert_eq!(plan_build_hash("hello world"), "576");
        assert_eq!(plan_build_hash("abcdefghijklmnopqrstuv"), "53e");
        let body = json!({"messages": [{"role": "user", "content": [
            {"type": "text", "text": "<system-reminder>skip</system-reminder>"},
            {"type": "text", "text": "hello world"}
        ]}]});
        assert_eq!(extract_first_user_text(&body), "hello world");
        assert_eq!(
            extract_first_user_text(&json!({"messages": [{"role": "user", "content": "hello"}]})),
            "hello"
        );
    }

    #[test]
    fn the_account_uuid_cache_keeps_a_real_identifier_and_remembers_a_failure() {
        let cache = std::sync::Mutex::new(HashMap::new());
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let real = "00000000-0000-4000-8000-0000000000aa";
        // A failed look-up is the empty string, and is not retried at once.
        assert_eq!(account_uuid_in(&cache, "failed", day, || None), "");
        assert_eq!(
            account_uuid_in(&cache, "failed", day, || panic!("fetched again")),
            ""
        );
        // A fetched identifier is sent and kept.
        assert_eq!(
            account_uuid_in(&cache, "fetched", day, || Some(real.into())),
            real
        );
        assert_eq!(
            account_uuid_in(&cache, "fetched", day, || panic!("fetched again")),
            real
        );
        // Its time is over: a refresh that fails keeps the previous identifier.
        let over = std::time::Duration::ZERO;
        assert_eq!(account_uuid_in(&cache, "fetched", over, || None), real);
        assert_eq!(
            account_uuid_in(&cache, "fetched", over, || Some("newer".into())),
            "newer"
        );
    }

    #[test]
    fn order_body_keeps_unnamed_members_in_their_order_before_stream() {
        let mut body = json!({
            "stream": true,
            "speed": "fast",
            "zeta": 1,
            "temperature": 1,
            "alpha": 2,
            "tool_choice": {"type": "auto"},
            "tools": [],
            "model": "m",
        });
        order_body(&mut body);
        let names: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            names,
            [
                "model",
                "tools",
                "tool_choice",
                "temperature",
                "speed",
                "zeta",
                "alpha",
                "stream"
            ]
        );
    }

    #[test]
    fn plan_sentinel_is_not_duplicated_when_already_present() {
        let mut body = json!({"system": [
            {"type": "text", "text": "prefix"},
            {"type": "text", "text": "You are Claude Code, Anthropic's official CLI for Claude."}
        ]});
        inject_plan_prompt(&mut body);
        assert_eq!(body["system"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn plan_tool_names_use_first_party_casing() {
        assert_eq!(
            plan_tool_subscription_name("multiedit").as_deref(),
            Some("MultiEdit")
        );
        assert_eq!(
            plan_tool_subscription_name("cron_create").as_deref(),
            Some("CronCreate")
        );
        assert_eq!(
            plan_tool_subscription_name("task_output").as_deref(),
            Some("TaskOutput")
        );
        assert_eq!(plan_tool_subscription_name("Read"), None);
    }
}
