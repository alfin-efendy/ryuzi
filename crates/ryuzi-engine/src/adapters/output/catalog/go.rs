//! OpenCode Go's public Model list (ADR 0084).
use super::{http, opencode, read_json, response, Effort, Endpoint, Interrupt, Value};
use crate::adapters::output::{credentials::Protected, opencode::device};
use crate::application::chat::Credential;
use crate::domain::turn::ModelLimits;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Api {
    ChatCompletions,
    Responses,
    Messages,
    GenerateContent,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub id: String,
    pub created: Option<u64>,
    pub owned_by: Option<String>,
    pub training: Option<bool>,
    pub zdr: Option<bool>,
    pub limited_regions: Option<bool>,
    pub name: String,
    pub family: Option<String>,
    pub api: Api,
    pub limits: ModelLimits,
    pub max_input_tokens: Option<u64>,
    pub tools: Option<bool>,
    pub effort: Vec<String>,
    pub input_price: Option<f64>,
    pub output_price: Option<f64>,
    pub monthly_usage: Value,
    pub max_tokens_field: Option<String>,
    pub reasoning_field: Option<String>,
    pub api_capabilities: Value,
    /// Which grant Console checked. Neither field is serialized to the picker cache.
    pub(in crate::adapters::output) grant_tag: Option<String>,
    pub(in crate::adapters::output) org_headers: Result<Vec<&'static str>, &'static str>,
}

/// A Console listing belongs to a local account revision and an organization.
#[derive(PartialEq, Eq)]
pub(super) struct Scope {
    account: String,
    revision: String,
    org: String,
}

impl Scope {
    pub(super) fn cache_tag(key: &Credential) -> Option<String> {
        if key.authorization.is_none() {
            return Some("public".into());
        }
        let scope = Self::of(key)?;
        let value = serde_json::json!([scope.account, scope.revision, scope.org]);
        Some(super::super::digest::sha256_hex(
            value.to_string().as_bytes(),
        ))
    }

    fn of(key: &Credential) -> Option<Self> {
        if device::reconnect(key) {
            return None;
        }
        Some(Self {
            account: key.account_id.clone()?,
            revision: key.revision.clone()?,
            org: key.authorization.as_deref()?["org_id"].as_str()?.into(),
        })
    }
}

impl Effort {
    pub fn show_go_warning(&self) -> bool {
        !self.0.lock().unwrap().skip_go_warning
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn go_port(&self) -> Option<u16> {
        self.0
            .lock()
            .unwrap()
            .go_port
            .or_else(|| std::env::var("RYUZI_TEST_GO_PORT").ok()?.parse().ok())
    }

    pub fn discover_go_for(
        &self,
        key: &Credential,
        stop: &Interrupt,
    ) -> Result<Vec<Model>, String> {
        match &key.authorization {
            Some(_) => device::permitted(&Protected::open(), self, key, stop),
            None => self.discover_go(stop),
        }
    }

    /// Whether the Models listed now are those of the account of `key`.
    pub(in crate::adapters::output) fn go_lists(&self, key: &Credential) -> bool {
        let state = self.0.lock().unwrap();
        let scope = Scope::of(key);
        !state.go.is_empty()
            && state.go_scope == scope
            && key.authorization.is_some() == scope.is_some()
    }

    pub fn refresh_go_for(&self, key: &Credential, models: Vec<Model>) {
        let mut state = self.0.lock().unwrap();
        state.go_scope = Scope::of(key);
        if key.authorization.is_some() && state.go_scope.is_none() {
            state.go.clear();
        } else {
            state.go = models;
        }
    }

    pub(in crate::adapters::output) fn forget_go(&self, key: &Credential) {
        let mut state = self.0.lock().unwrap();
        if state.go_scope.is_some() && state.go_scope == Scope::of(key) {
            state.go.clear();
            state.go_scope = None;
        }
    }

    pub(in crate::adapters::output) fn go_endpoint(&self) -> Endpoint {
        let endpoint = Endpoint::parse(opencode::GO_BASE).expect("fixed Go endpoint");
        #[cfg(any(test, feature = "testing"))]
        let endpoint = match self.go_port() {
            Some(port) => {
                Endpoint::parse(&format!("http://127.0.0.1:{port}/inference/go")).unwrap()
            }
            None => endpoint,
        };
        endpoint
    }

    /// The worker reads a snapshot. Only the caller of a completed, uncancelled
    /// discovery installs it, alongside the resolver's IDs.
    pub fn discover_go(&self, stop: &Interrupt) -> Result<Vec<Model>, String> {
        fetch(&self.go_endpoint(), stop)
    }

    pub fn refresh_go(&self, models: Vec<Model>) {
        let mut state = self.0.lock().unwrap();
        state.go_scope = None;
        state.go = models;
    }

    pub fn go_model(&self, id: &str) -> Option<Model> {
        self.0
            .lock()
            .unwrap()
            .go
            .iter()
            .find(|row| row.id == id)
            .cloned()
    }

    pub(in crate::adapters::output) fn go_model_for(
        &self,
        key: &Credential,
        id: &str,
    ) -> Option<Model> {
        self.scoped_go(key, |rows| rows.iter().find(|row| row.id == id).cloned())
    }

    pub(in crate::adapters::output) fn go_ids(&self, key: &Credential) -> Vec<String> {
        self.scoped_go(key, |rows| rows.iter().map(|row| row.id.clone()).collect())
    }

    fn scoped_go<T>(&self, key: &Credential, read: impl FnOnce(&[Model]) -> T) -> T {
        let mut state = self.0.lock().unwrap();
        if key.authorization.is_some() != state.go_scope.is_some()
            || Scope::of(key) != state.go_scope
        {
            state.go.clear();
            state.go_scope = None;
        }
        read(&state.go)
    }
}

fn fetch(endpoint: &Endpoint, stop: &Interrupt) -> Result<Vec<Model>, String> {
    let reply = http::discovery(
        endpoint,
        opencode::GO_MODELS,
        &opencode::GO_CATALOG_HEADERS,
        None,
        Some(stop),
    );
    response(reply)
        .and_then(read_json)
        .and_then(|list| decode(&list))
        .map_err(|error| format!("OpenCode Go catalog ({}): {error}", opencode::GO_BASE))
}

fn decode(list: &Value) -> Result<Vec<Model>, String> {
    let data = list["data"]
        .as_array()
        .filter(|_| list["object"] == "list")
        .ok_or("Invalid model list.")?;
    let rows: Vec<_> = data.iter().filter_map(model).collect();
    if rows.is_empty() {
        return Err("No eligible text models listed.".into());
    }
    Ok(rows)
}

pub(super) fn model(row: &Value) -> Option<Model> {
    let id = row["id"].as_str()?;
    let price = |side: &str| {
        row["cost"]["text"][side]["price"]
            .as_f64()
            .filter(|p| *p >= 0.0)
    };
    let input_price = price("input");
    let output_price = price("output");
    if id.trim().is_empty()
        || id.chars().any(char::is_control)
        || row.get("object").is_some_and(|v| v != "model")
        || row.get("type").is_some_and(|v| v != "chat")
        || row["status"] == "deprecated"
        || ["input", "output"].iter().any(|side| {
            row["modalities"]
                .get(*side)
                .is_some_and(|v| !super::items(v).any(|item| item == "text"))
        })
    {
        return None;
    }
    let family = row["family"].as_str();
    let (api, entry) = route(row, id, family)?;
    let compatibility = &entry["compatibility"];
    let limit = |field: &str| row["limit"][field].as_u64().filter(|n| *n > 0);
    let caps = &row["capabilities"];
    Some(Model {
        id: id.into(),
        created: row["created"].as_u64(),
        owned_by: row["owned_by"].as_str().map(str::to_owned),
        training: row["go"]["training"].as_bool(),
        zdr: row["go"]["zdr"].as_bool(),
        limited_regions: row["go"]["limited_regions"].as_bool(),
        name: row["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
            .unwrap_or(id)
            .into(),
        family: family.map(str::to_owned),
        api,
        limits: ModelLimits {
            context_window: limit("context"),
            max_output_tokens: limit("output"),
        },
        max_input_tokens: limit("input"),
        tools: caps["tools"]["supported"].as_bool(),
        effort: super::items(&caps["reasoning"]["effort"])
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
            .map(str::to_owned)
            .collect(),
        input_price,
        output_price,
        monthly_usage: row["go"]["monthly_usage"].clone(),
        max_tokens_field: compatibility["max_tokens_field"]
            .as_str()
            .filter(|v| matches!(*v, "max_tokens" | "max_completion_tokens"))
            .map(str::to_owned),
        reasoning_field: compatibility["reasoning_field"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        api_capabilities: entry["capabilities"].clone(),
        grant_tag: None,
        org_headers: Ok(Vec::new()),
    })
}

fn route<'a>(row: &'a Value, id: &str, family: Option<&str>) -> Option<(Api, &'a Value)> {
    let recommended = row.get("recommended_api");
    if let Some(map) = row.get("api") {
        // serde_json's preserve_order feature keeps declaration order.
        let map = map.as_object()?;
        let preferred = recommended
            .and_then(Value::as_str)
            .and_then(|name| eligible(name, map.get(name).filter(|v| v.is_object())?));
        return preferred.or_else(|| {
            map.iter()
                .filter(|(_, entry)| entry.is_object())
                .find_map(|(name, entry)| eligible(name, entry))
        });
    }
    if let Some(name) = recommended {
        return eligible(name.as_str()?, &Value::Null);
    }
    let messages = family.into_iter().chain([id]).any(|s| {
        let lower = s.to_ascii_lowercase();
        lower.starts_with("claude") || lower.starts_with("qwen")
    });
    Some((
        if messages {
            Api::Messages
        } else {
            Api::ChatCompletions
        },
        &Value::Null,
    ))
}

fn eligible<'a>(name: &str, entry: &'a Value) -> Option<(Api, &'a Value)> {
    let (api, base, sdks): (_, _, &[&str]) = match name {
        "chat-completions" => (
            Some(Api::ChatCompletions),
            "/openai/v1",
            &["openai-compatible"],
        ),
        "responses" => (
            Some(Api::Responses),
            "/openai/v1",
            &["openai/responses", "openai-compatible/responses"],
        ),
        "messages" => (Some(Api::Messages), "/anthropic/v1", &["anthropic"]),
        "generate-content" => (Some(Api::GenerateContent), "/google/v1beta", &["google"]),
        // Recognized, but not spoken by Ryuzi yet (ADR 0084).
        "interactions" => (None, "/google/v1beta", &["google/interactions"]),
        _ => return None,
    };
    if entry
        .get("base_url")
        .is_some_and(|v| v.as_str().and_then(|s| s.strip_prefix(opencode::GO_BASE)) != Some(base))
        || entry.get("sdk").is_some_and(|v| !v.is_object())
        || entry["sdk"].get("opencodeai").is_some_and(|v| {
            !v.as_str()
                .and_then(|s| s.strip_prefix("@opencode/ai/providers/"))
                .is_some_and(|sdk| sdks.contains(&sdk))
        })
    {
        return None;
    }
    Some((api?, entry))
}

#[cfg(test)]
mod tests {
    use super::super::tests::serve;
    use super::*;
    use serde_json::json;

    #[test]
    fn go_catalog_print_resolves_exact_ids_and_refuses_vanished_models() {
        use crate::adapters::output::credentials::Memory;
        use crate::adapters::output::opencode::OpenCodeGo;
        use crate::application::chat::{Chat, Credential, Provider};
        use std::sync::Arc;

        let body = json!({"object":"list","data":[
            {"id":"m/x::1","limit":{"context":5000,"output":200},"capabilities":{"reasoning":{"effort":["low","high"]}}},
            {"id":"bare"}
        ]});
        let (endpoint, worker) = serve(vec![("200 OK", "application/json", body.to_string())]);
        let effort = Effort::default();
        effort.go_loopback(
            endpoint
                .host_header()
                .split_once(':')
                .unwrap()
                .1
                .parse()
                .unwrap(),
        );
        let key = Credential::api_key("test-go-key-0001");
        let go = Arc::new(OpenCodeGo::for_print(effort.clone(), &key).unwrap());
        let store = Memory::default().with(OpenCodeGo::ID, key.clone());
        let mut chat = Chat::new(vec![go.clone()], Box::new(store));
        chat.login(OpenCodeGo::ID).unwrap();
        assert_eq!(
            chat.choose_headless("opencode-go::m/x::1").unwrap(),
            "m/x::1"
        );
        assert!(chat.choose_headless("opencode-go::gone").is_err());
        assert_eq!(chat.active().unwrap().id, "m/x::1");
        assert_eq!(
            chat.resolve("opencode-go::m/x::1").unwrap().provider,
            OpenCodeGo::ID
        );
        assert_eq!(chat.resolve("bare").unwrap().provider, OpenCodeGo::ID);
        assert_eq!(
            go.model_limits("m/x::1", &key),
            ModelLimits {
                context_window: Some(5000),
                max_output_tokens: Some(200)
            }
        );
        assert_eq!(
            effort.levels(OpenCodeGo::ID, "m/x::1").choices,
            ["low", "high"]
        );
        chat.update_listing(OpenCodeGo::ID, vec!["other".into()]);
        assert!(chat.choose("opencode-go::m/x::1").is_err());
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].line.starts_with("GET "));
    }

    #[test]
    fn go_catalog_refuses_an_active_model_that_vanished_on_reload_before_sending() {
        use crate::adapters::output::opencode::OpenCodeGo;
        use crate::application::chat::{Credential, Provider, Request};
        use crate::domain::turn::TurnError;

        let effort = Effort::default();
        let reply = "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
        let (endpoint, worker) = serve(vec![("200 OK", "text/event-stream", reply.into()); 2]);
        effort.go_loopback(
            endpoint
                .host_header()
                .split_once(':')
                .unwrap()
                .1
                .parse()
                .unwrap(),
        );
        let go = OpenCodeGo::new(effort.clone());
        let list = |id: &str| decode(&json!({"object":"list","data":[{"id":id}]})).unwrap();
        effort.refresh_go(list("kept"));
        let key = Credential::api_key("test-go-key-0001");
        let sent = std::cell::Cell::new(0);
        let send = |model: &str| {
            let request = Request {
                model: model.into(),
                messages: Vec::new(),
                tools: Vec::new(),
                context: Default::default(),
            };
            go.stream(
                &request,
                &key,
                &mut |_| sent.set(sent.get() + 1),
                &mut |_| sent.set(sent.get() + 1),
                &Interrupt::default(),
            )
            .map(|reply| reply.text)
        };
        let unavailable =
            TurnError::Invalid("OpenCode Go model unavailable. Reload /model.".into());
        assert_eq!(send("kept").unwrap(), "ok");
        effort.refresh_go(list("other"));
        let before = sent.get();
        assert_eq!(send("kept"), Err(unavailable));
        assert_eq!(sent.get(), before);
        assert_eq!(send("other").unwrap(), "ok");
        let requests = worker.join().unwrap();
        assert_eq!(requests[0].body["model"], "kept");
        assert_eq!(requests[1].body["model"], "other");
    }

    #[test]
    fn go_device_discovery_rechecks_config_and_isolates_grants() {
        use crate::adapters::output::opencode::OpenCodeGo;
        use crate::application::chat::Provider;
        let effort = Effort::default();
        let go = OpenCodeGo::new(effort.clone());
        let mut key = Credential::oauth(
            json!({
                "plan_provider":"opencode-go","access_token":"test-go-access",
                "client_id":"opencode-cli","refresh_token":"test-go-refresh","expires_at":u64::MAX,
                "server":"https://opencode.ai/console","org_id":"test-org"
            }),
            Some("account".into()),
        )
        .unwrap();
        key.revision = Some("first".into());
        let public = json!({"object":"list","data":[{"id":"one"},{"id":"two"}]});
        let (server, worker) = serve(vec![
            ("200 OK", "application/json", "{}".into()),
            (
                "200 OK",
                "application/json",
                json!({"providers":{"opencode-go":{"models":{"one":{"disabled":true}}}}})
                    .to_string(),
            ),
            ("200 OK", "application/json", public.to_string()),
            ("200 OK", "application/json", "{}".into()),
            (
                "200 OK",
                "application/json",
                json!({"providers":{"opencode-go":{"models":{
                    "one":{"disabled":true},"two":{"disabled":true}
                }}}})
                .to_string(),
            ),
            ("200 OK", "application/json", public.to_string()),
        ]);
        effort.go_loopback(
            server
                .host_header()
                .split_once(':')
                .unwrap()
                .1
                .parse()
                .unwrap(),
        );
        let rows = effort.discover_go_for(&key, &Interrupt::default()).unwrap();
        assert_eq!(
            rows.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["two"]
        );
        effort.refresh_go_for(&key, rows.clone());
        let ids = |key: &Credential| go.connect(key).unwrap().models.unwrap();
        assert_eq!(ids(&key), ["two"]);
        let mut changed = key.clone();
        changed.revision = Some("second".into());
        assert!(ids(&changed).is_empty());
        assert!(ids(&key).is_empty(), "switching back requires rediscovery");
        effort.refresh_go_for(&key, rows.clone());
        changed = key.clone();
        changed.account_id = Some("another".into());
        assert!(ids(&changed).is_empty());
        effort.refresh_go_for(&key, rows.clone());
        changed = key.clone();
        std::sync::Arc::make_mut(changed.authorization.as_mut().unwrap())["org_id"] =
            json!("new-org");
        assert!(ids(&changed).is_empty());
        effort.refresh_go_for(&key, rows);
        assert!(ids(&Credential::api_key("test-go-key-0001")).is_empty());
        assert!(effort.discover_go_for(&key, &Interrupt::default()).is_err());
        effort.refresh_go(vec![]);
        assert!(ids(&key).is_empty());
        effort.refresh_go(decode(&public).unwrap());
        assert!(ids(&key).is_empty());
        let requests = worker.join().unwrap();
        for i in [1, 4] {
            assert_eq!(requests[i].line, "GET /console/api/v2/config HTTP/1.1\r\n");
            assert!(requests[i].head.contains("x-org-id: test-org\r\n"));
        }
    }

    #[test]
    fn discovery_and_reload_are_keyless_and_current() {
        let (server, worker) = serve(
            ["old", "new"]
                .map(|id| {
                    (
                        "200 OK",
                        "application/json",
                        json!({"object":"list","data":[{"object":"model","id":id}]}).to_string(),
                    )
                })
                .into(),
        );
        let host = server.host_header();
        let endpoint = Endpoint::parse(&format!("http://{host}/inference/go")).unwrap();
        for id in ["old", "new"] {
            let rows = fetch(&endpoint, &Interrupt::default()).unwrap();
            assert_eq!(rows.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [id]);
        }
        for request in worker.join().unwrap() {
            assert_eq!(request.line, "GET /inference/go/v1/models HTTP/1.1\r\n");
            let agent = crate::identity::USER_AGENT;
            let expected = format!("Accept: application/json\r\nUser-Agent: {agent}\r\nHost: {host}\r\nConnection: close\r\n");
            assert_eq!(request.head, expected);
            assert!(request.body.is_null());
        }
    }

    #[test]
    fn go_catalog_keeps_ownership_and_policy_separate_from_allowances() {
        let rows = decode(&json!({"object":"list","data":[
            {"object":"model","id":"sparse","created":120,"owned_by":"example",
             "go":{"training":false,"zdr":true,"limited_regions":false}}
        ]}))
        .unwrap();
        let m = &rows[0];
        assert_eq!(
            (m.created, m.owned_by.as_deref()),
            (Some(120), Some("example"))
        );
        assert_eq!(
            (m.training, m.zdr, m.limited_regions),
            (Some(false), Some(true), Some(false))
        );
        assert!(m.monthly_usage.is_null());
    }

    #[test]
    fn ordered_text_models_keep_metadata_and_sparse_ids() {
        let monthly = json!({"go":10,"go-plus":25,"go-teams":50});
        let list = json!({"object":"list","data":[
            {"object":"model","id":"z/Chat::V1","canonical_id":"other","name":"Example","type":"chat",
            "family":"small","modalities":{"input":["image","text"],"output":["text"]},
            "capabilities":{"tools":{"supported":false},"reasoning":{"effort":["low","high"]}},
            "limit":{"context":8192,"input":6000,"output":2000},
            "cost":{"text":{"input":{"price":0.5},"output":{"price":2}}},
            "go":{"monthly_usage":monthly}},
            {"id":"  "},{"id":"old","status":"deprecated"},{"id":"demo-free"},
            {"id":"zero","cost":{"text":{"input":{"price":0},"output":{"price":0}}}},
            {"id":"wrong","type":"embedding"},{"id":"audio","modalities":{"input":["audio"]}},
            {"id":"image","modalities":{"output":["image"]}},{"id":"bad","object":"other"},
            {"id":"a","name":"","cost":{"text":{"input":{"price":0}}}},
            {"object":"model","id":"b"}
        ]});
        let rows = decode(&list).unwrap();
        assert_eq!(
            rows.iter()
                .map(|m| (m.id.as_str(), m.name.as_str()))
                .collect::<Vec<_>>(),
            [
                ("z/Chat::V1", "Example"),
                ("demo-free", "demo-free"),
                ("zero", "zero"),
                ("a", "a"),
                ("b", "b")
            ]
        );
        let m = &rows[0];
        assert_eq!(m.family.as_deref(), Some("small"));
        assert_eq!(
            (
                m.limits.context_window,
                m.max_input_tokens,
                m.limits.max_output_tokens
            ),
            (Some(8192), Some(6000), Some(2000))
        );
        assert_eq!(m.tools, Some(false));
        assert_eq!(m.effort, ["low", "high"]);
        assert_eq!((m.input_price, m.output_price), (Some(0.5), Some(2.0)));
        assert_eq!(m.monthly_usage, monthly);
        assert_eq!(
            (rows[2].input_price, rows[2].output_price),
            (Some(0.0), Some(0.0))
        );
        assert_eq!(
            (rows[3].input_price, rows[3].output_price),
            (Some(0.0), None)
        );
        assert_eq!(
            (rows[4].input_price, rows[4].output_price, rows[4].tools),
            (None, None, None)
        );
    }

    /// The row shapes of the public Go list on 2026-12-22.
    #[test]
    fn free_go_models_are_listed_on_their_advertised_route() {
        let row = |id: &str, api: &str, sdk: &str| {
            json!({"object":"model","id":id,"type":"chat",
                "cost":{"text":{"input":{"price":0,"cache":{"read":0}},"output":{"price":0}}},
                "api":{(api):{"base_url":"https://opencode.ai/inference/go/openai/v1",
                    "sdk":{"opencodeai":format!("@opencode/ai/providers/{sdk}")}}},
                "recommended_api":api})
        };
        let rows = decode(&json!({"object":"list","data":[
            row("beam-contributor", "chat-completions", "openai-compatible"),
            row("iceman-contributor-free", "chat-completions", "openai-compatible"),
            row("subq-savant-1.4-free", "responses", "openai-compatible/responses"),
            row("mismatched-free", "chat-completions", "openai-compatible/responses"),
        ]}))
        .unwrap_or_default();
        assert_eq!(
            rows.iter()
                .map(|m| (m.id.as_str(), m.api))
                .collect::<Vec<_>>(),
            [
                ("beam-contributor", Api::ChatCompletions),
                ("iceman-contributor-free", Api::ChatCompletions),
                ("subq-savant-1.4-free", Api::Responses)
            ]
        );
    }

    fn routes(rows: Value) -> Vec<Api> {
        decode(&json!({"object":"list","data":rows}))
            .unwrap()
            .into_iter()
            .map(|m| m.api)
            .collect()
    }

    #[test]
    fn recommendations_then_declaration_order_then_undeclared_defaults() {
        use Api::*;
        assert_eq!(
            routes(json!([
                {"id":"Qwen-v2","api":{"messages":{},"responses":{}},"recommended_api":"responses"},
                {"id":"first","api":{"responses":{},"messages":{}}},
                {"id":"second","api":{"messages":{},"responses":{}}},
                {"id":"alone","recommended_api":"generate-content"},
                {"id":"google","recommended_api":"interactions","api":{"interactions":{},"generate-content":{}}},
                {"id":"Claude-X"},{"id":"other","family":"QWEN3"},{"id":"sparse"},
                {"id":"Qwen","api":{}},{"id":"Claude","recommended_api":"unknown"},
                {"id":"Qwen-y","api":{"interactions":{}}},{"id":"bad","api":null}
            ])),
            [
                Responses,
                Responses,
                Messages,
                GenerateContent,
                GenerateContent,
                Messages,
                Messages,
                ChatCompletions
            ]
        );
    }

    #[test]
    fn fixed_go_routes_reject_conflicts_and_skip_unsupported_entries() {
        use Api::*;
        for (protocol, base, sdk, eligible) in [
            (
                "chat-completions",
                "openai/v1",
                "openai-compatible",
                Some(ChatCompletions),
            ),
            (
                "responses",
                "openai/v1",
                "openai/responses",
                Some(Responses),
            ),
            ("messages", "anthropic/v1", "anthropic", Some(Messages)),
            (
                "generate-content",
                "google/v1beta",
                "google",
                Some(GenerateContent),
            ),
            ("interactions", "google/v1beta", "google/interactions", None),
        ] {
            let entry = json!({"base_url":format!("https://opencode.ai/inference/go/{base}"),
                "sdk":{"opencodeai":format!("@opencode/ai/providers/{sdk}")}});
            let mut bad_sdk = entry.clone();
            bad_sdk["sdk"]["opencodeai"] = json!("unknown");
            let fallback = if protocol == "messages" {
                ("responses", Responses)
            } else {
                ("messages", Messages)
            };
            let actual = routes(json!([
                {"id":"ok","api":{(protocol):entry}},
                {"id":"Qwen","api":{(protocol):bad_sdk}},
                {"id":"foreign","api":{(protocol):{"base_url":"https://example.test/v1"}}},
                {"id":"paid","api":{(protocol):{"base_url":"https://opencode.ai/inference/openai/v1"}}},
                {"id":"fallback","recommended_api":protocol,"api":{(protocol):bad_sdk,(fallback.0):{}}}
            ]));
            assert_eq!(
                actual,
                eligible.into_iter().chain([fallback.1]).collect::<Vec<_>>(),
                "{protocol}"
            );
        }
    }

    #[test]
    fn compatibility_and_capabilities_belong_to_the_selected_api() {
        let list = json!({"object":"list","data":[{"id":"qwen","recommended_api":"chat-completions","api":{
            "messages":{"compatibility":{"reasoning_field":"wrong"}},
            "chat-completions":{"compatibility":{"max_tokens_field":"max_completion_tokens","reasoning_field":"reasoning_content"},
            "capabilities":{"effort_updates":true}}
        }}]});
        let rows = decode(&list).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].max_tokens_field.as_deref(),
            Some("max_completion_tokens")
        );
        assert_eq!(
            rows[0].reasoning_field.as_deref(),
            Some("reasoning_content")
        );
        assert_eq!(rows[0].api_capabilities["effort_updates"], true);
    }

    #[test]
    fn invalid_empty_and_unreachable_catalogs_refuse_before_inference() {
        for body in [
            "{",
            r#"{"object":"list","data":[]}"#,
            r#"{"object":"list","data":[{"id":"old","status":"deprecated"}]}"#,
            r#"{"object":"other","data":[{"id":"valid"}]}"#,
            r#"{"object":"list","data":{}}"#,
        ] {
            let (endpoint, worker) = serve(vec![("200 OK", "application/json", body.into())]);
            assert!(fetch(&endpoint, &Interrupt::default())
                .unwrap_err()
                .contains("OpenCode Go"));
            assert!(worker.join().unwrap()[0].line.starts_with("GET "));
            assert!(fetch(&endpoint, &Interrupt::default())
                .unwrap_err()
                .contains("OpenCode Go"));
        }
    }
}
