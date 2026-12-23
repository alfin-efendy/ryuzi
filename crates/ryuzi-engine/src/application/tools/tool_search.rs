//! Deferred tools. The Session journal already records the exact names in each
//! successful result, including results before a manual summary.
use super::{deferred, messaging, Judgement, ToolSpec, ToolUse, TOOLS};
use crate::domain::action::{Content, Outcome, ToolResult};
use crate::domain::session::Message;
use crate::domain::turn::is_whitespace;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fmt::Write;

pub(super) const SPEC: ToolSpec = ToolSpec {
    name: "ToolSearch",
    description: "Load deferred tools before calling them. Use select:<name>,<name> for exact \
                  names or search by keywords such as +web fetch. A plus marks a required \
                  word. Each line inside <functions> gives a matching tool's name, description \
                  and parameters.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"query":{"description":"Query to find deferred tools. Use \"select:<tool_name>\" for direct selection, or keywords to search.","type":"string"},"max_results":{"description":"Maximum number of results to return (default: 5)","default":5,"type":"number"}},"required":["query"],"additionalProperties":false}"#,
};

/// The first line of an announcement of deferred tools, before their names.
pub(super) const NOW_AVAILABLE: &str = "The following deferred tools are now available via ToolSearch. Their schemas are NOT loaded — calling them directly will fail with InputValidationError. Use ToolSearch with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:\n";

/// Whether the Model with this name has tool search. The six strings are read from the
/// comparator's code; `claude-3-5-sonnet` is measured (measurement n99, case ts-unsupported-model).
pub(super) fn has_tool_search(model: &str) -> bool {
    let name = model.to_lowercase();
    const WITHOUT: [&str; 6] = [
        "claude-3-opus",
        "claude-3-sonnet",
        "claude-3-haiku",
        "claude-3-5-sonnet",
        "claude-3-5-haiku",
        "claude-3-7-sonnet",
    ];
    !WITHOUT.iter().any(|without| name.contains(without))
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Discovery {
    pub disabled: bool,
    pub loaded: BTreeSet<&'static str>,
    prior: Option<BTreeSet<&'static str>>,
}

impl Discovery {
    pub fn compact(&mut self) {
        self.prior = Some(self.loaded.clone());
    }

    pub fn clear(&mut self) {
        self.loaded.clear();
        self.prior = None;
    }

    /// Accept the entire result or none of it. A mixed selection can include
    /// eager definitions, but only eligible deferred names change the inventory.
    fn recorded(&mut self, result: &ToolResult, pool: &[ToolSpec]) {
        if !matches!(result.outcome, Outcome::Ran(None | Some(false))) || result.image.is_some() {
            return;
        }
        let Some(body) = result
            .content
            .strip_prefix("<functions>\n")
            .and_then(|s| s.strip_suffix("\n</functions>"))
        else {
            return;
        };
        let mut hits = Vec::new();
        for line in body.split('\n') {
            let Some(name) = definition_name(line) else {
                return;
            };
            if let Some(tool) = pool.iter().find(|tool| tool.name == name) {
                hits.push(tool.name);
            }
        }
        self.loaded.extend(hits);
    }

    pub(super) fn restore<'a>(
        &mut self,
        messages: impl Iterator<Item = (&'a Message, &'a [usize])>,
        pool: &[ToolSpec],
    ) {
        self.clear();
        let mut searches = BTreeSet::new();
        for (message, invalid_flags) in messages {
            match message {
                Message::Summary(_) => {
                    searches.clear();
                    self.compact();
                }
                Message::AssistantBlocks(blocks) => {
                    searches.clear();
                    searches.extend(blocks.iter().filter_map(|block| match block {
                        Content::ToolUse(call) if call.name == SPEC.name => Some(call.id.as_str()),
                        _ => None,
                    }));
                }
                Message::UserBlocks(blocks) => {
                    for (index, block) in blocks.iter().enumerate() {
                        let Content::ToolResult(result) = block else {
                            continue;
                        };
                        if searches.remove(result.tool_use_id.as_str())
                            && !invalid_flags.contains(&index)
                        {
                            self.recorded(result, pool);
                        }
                    }
                }
                Message::User(_) | Message::ExpandedPrompt { .. } | Message::Assistant(_) => {
                    searches.clear()
                }
                Message::System(_) | Message::Attached(_) => {}
            }
        }
    }
}

// Read only the name from a correlated successful result. Current policy and
// current definitions still decide what to send when the Session reopens.
fn definition_name(line: &str) -> Option<String> {
    let definition = line
        .strip_prefix("<function>")?
        .strip_suffix("</function>")?;
    let value: Value = serde_json::from_str(definition).ok()?;
    value["description"].as_str()?;
    value["parameters"].as_object()?;
    Some(value["name"].as_str()?.to_owned())
}

impl Judgement {
    pub(super) fn pool(&self) -> Vec<ToolSpec> {
        self.pool_for("")
    }

    pub(super) fn pool_for(&self, model: &str) -> Vec<ToolSpec> {
        if self.discovery.disabled || self.disabled(SPEC.name) || self.places.root().is_none() {
            return Vec::new();
        }
        let mut pool = TOOLS
            .into_iter()
            .filter(|t| deferred(t.name) && !self.disabled_for(t.name, model, None))
            .collect::<Vec<_>>();
        pool.sort_by_key(|t| t.name);
        if self.takes_protocol() {
            if let Some(send) = pool.iter_mut().find(|t| t.name == messaging::SEND.name) {
                *send = messaging::SEND_TEAMED;
            }
        }
        pool.extend(self.enabled_mcp(model));
        pool
    }

    pub(crate) fn announcement(&self) -> Option<String> {
        self.announcement_for("")
    }

    /// Whether a request to `model` searches for deferred tools: the Model has tool search and
    /// something is deferred. The tools a request offers, its announcements and the calls it may
    /// make of an added server tool all follow this one decision.
    pub(super) fn searching(&self, model: &str) -> bool {
        has_tool_search(model) && !self.pool_for(model).is_empty()
    }

    pub(crate) fn announcement_for(&self, model: &str) -> Option<String> {
        if !self.searching(model) {
            return None;
        }
        let pool = self.pool_for(model);
        // A tool a list change added has its own announcement after the call's result.
        let names = pool
            .iter()
            .map(|t| t.name)
            .filter(|name| !self.mcp_added.contains(name))
            .collect::<Vec<_>>();
        // Never a header without a tool.
        if names.is_empty() {
            return None;
        }
        let mut text = String::new();
        if let Some(prior) = &self.discovery.prior {
            let loaded = names
                .iter()
                .copied()
                .filter(|name| prior.contains(name))
                .collect::<Vec<_>>();
            if !loaded.is_empty() {
                text.push_str("The following tools were loaded earlier in this conversation, but their schemas are no longer in your context. A call without the schema can have wrong or missing input. Before you call one of them, use ToolSearch with query \"select:<name>[,<name>...]\" to load its schema. Load only the tools that you need. The tools are:\n");
                text.push_str(&loaded.join("\n"));
                text.push_str("\n\n");
            }
            text.push_str("The following deferred tools are available via ToolSearch. Their schemas are NOT loaded. Use ToolSearch with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:\n");
        } else {
            text.push_str(NOW_AVAILABLE);
        }
        text.push_str(&names.join("\n"));
        Some(text)
    }

    pub(super) fn search(
        &self,
        call: &ToolUse,
        shell: bool,
        model: &str,
    ) -> Result<Search, String> {
        let hits = find(call, &self.pool_for(model), &self.offered_for(shell, model))?;
        if hits.is_empty() {
            return Ok(Search {
                text: "No matching deferred tools found".into(),
                names: Vec::new(),
            });
        }
        let mut names = Vec::new();
        let mut text = String::from("<functions>\n");
        for tool in hits {
            if deferred(tool.name) {
                names.push(tool.name);
            }
            let parameters: Value = serde_json::from_str(tool.schema).expect("tool schema");
            let definition =
                json!({"description":tool.description,"name":tool.name,"parameters":parameters});
            writeln!(text, "<function>{definition}</function>").unwrap();
        }
        text.push_str("</functions>");
        Ok(Search { text, names })
    }
}

pub(super) struct Search {
    pub text: String,
    pub names: Vec<&'static str>,
}

/// The issue of an input whose parameter `key` is `value`, which is not of the type `expected`.
pub(super) fn mistyped(key: &str, expected: &str, value: &Value) -> String {
    let kind = match value {
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Bool(_) => "boolean",
        Value::Array(_) => "array",
        Value::Null => "null",
        Value::Object(_) => "object",
    };
    format!("The parameter `{key}` type is expected as `{expected}` but provided as `{kind}`")
}

pub(super) fn query(call: &ToolUse) -> Result<(&str, isize), String> {
    let invalid = |key: &str, expected: &str, value: Option<&Value>| {
        let issue = match value {
            None => format!("The required parameter `{key}` is missing"),
            Some(value) => mistyped(key, expected, value),
        };
        format!("InputValidationError: ToolSearch failed due to the following issue:\n{issue}")
    };
    let query = call
        .text("query")
        .ok_or_else(|| invalid("query", "string", call.input.get("query")))?;
    let limit = match call.input.get("max_results") {
        None => 5,
        Some(n) => n
            .as_f64()
            .or_else(|| n.as_str()?.trim_matches(is_whitespace).parse().ok())
            .filter(|value| value.is_finite())
            .ok_or_else(|| invalid("max_results", "number", Some(n)))? as isize,
    };
    Ok((query, limit))
}

// Where tool-search-queries-print.json is silent, follow STATIC-READING.md §3
// (chunk-19h2agpx.js, BFn): shortcuts bypass slicing, ties retain pool order.
fn find(call: &ToolUse, pool: &[ToolSpec], offered: &[ToolSpec]) -> Result<Vec<ToolSpec>, String> {
    let mut remaining = 16_384usize;
    let (query, limit) = query(call)?;
    let query = query
        .chars()
        .take_while(|c| {
            if c.len_utf16() > remaining {
                return false;
            }
            remaining -= c.len_utf16();
            true
        })
        .collect::<String>()
        .to_lowercase();
    let mut hits = Vec::new();
    let exact = |name: &str| {
        let name = name.trim_matches(is_whitespace);
        // KillShell names TaskStop (fixtures/context/bg-output-search-print.json).
        let name = match name.eq_ignore_ascii_case("KillShell") {
            true => "TaskStop",
            false => name,
        };
        pool.iter()
            .chain(offered)
            .find(|t| t.name.eq_ignore_ascii_case(name))
    };
    if let Some(list) = query
        .strip_prefix("select:")
        .filter(|s| !s.is_empty() && !s.contains(['\n', '\r', '\u{2028}', '\u{2029}']))
    {
        for name in list.split(',').take(64) {
            if let Some(tool) = exact(name) {
                if !hits.contains(tool) {
                    hits.push(*tool);
                }
            }
        }
        return Ok(hits);
    }
    if let Some(tool) = exact(&query) {
        return Ok(vec![*tool]);
    }
    let terms = query
        .split(is_whitespace)
        .filter(|term| !term.is_empty())
        .take(32)
        .collect::<Vec<_>>();
    let mut ranked = pool
        .iter()
        .map(|t| (score(t, &terms), *t))
        .filter(|(n, _)| *n > 0)
        .collect::<Vec<_>>();
    ranked.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let end = if limit < 0 {
        ranked.len().saturating_sub(limit.unsigned_abs())
    } else {
        limit as usize
    };
    Ok(ranked.into_iter().take(end).map(|(_, t)| t).collect())
}

fn score(tool: &ToolSpec, terms: &[&str]) -> usize {
    let name = tool.name.to_lowercase();
    let mut split = String::new();
    let mut lower = false;
    for c in tool.name.chars() {
        if lower && c.is_ascii_uppercase() {
            split.push('_');
        }
        split.push(c.to_ascii_lowercase());
        lower = c.is_ascii_lowercase();
    }
    let parts = split.split('_').collect::<Vec<_>>();
    let description = tool.description.to_lowercase();
    // BFn scores whole words in the search hint separately from the description.
    // Built-in hints in chunk-706v46py.js, chunk-apeq4vjx.js and chunk-gdz2eg6a.js; the Cron
    // tools' in chunk-rz4hgjf2.js, chunk-5pzn55q5.js and chunk-ct7s4x2p.js.
    let hint = match tool.name {
        "CronCreate" => "schedule a recurring or one-shot prompt",
        "CronDelete" => "cancel a scheduled cron job",
        "CronList" => "list active cron jobs",
        "WebSearch" => "search the web for current information",
        "WebFetch" => "fetch and extract content from a url",
        "NotebookEdit" => "edit jupyter notebook cells (.ipynb)",
        "ExitPlanMode" => "present plan for approval and start coding (plan mode only)",
        "EnterPlanMode" => "switch to plan mode to design an approach before coding",
        _ => "",
    };
    let mut score = 0;
    for &word in terms {
        let term = word.strip_prefix('+').unwrap_or(word);
        if term.is_empty() {
            continue;
        }
        let part = if parts.contains(&term) {
            10
        } else if parts.iter().any(|p| p.contains(term)) {
            5
        } else {
            0
        };
        let full = if name == term {
            10
        } else if name.contains(term) {
            3
        } else {
            0
        };
        let whole_word = |text: &str| {
            text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .any(|w| w == term)
        };
        let described = whole_word(&description);
        let hinted = whole_word(hint);
        if word.starts_with('+') && part + full == 0 && !described && !hinted {
            return 0;
        }
        score += part + full;
        if hinted {
            score += 4;
        }
        if described {
            score += 2;
        }
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tool_search_support_depends_on_the_model_name() {
        let unsupported = [
            "claude-3-opus",
            "claude-3-sonnet",
            "claude-3-haiku",
            "claude-3-5-sonnet",
            "claude-3-5-haiku",
            "claude-3-7-sonnet",
        ];
        for name in unsupported {
            assert!(!has_tool_search(&format!("{name}-20250101")), "{name}");
            assert!(!has_tool_search(&format!("x-{name}-y")), "{name}");
            assert!(!has_tool_search(&name.to_uppercase()), "{name}");
        }
        for name in [
            "claude-opus-5-5",
            "claude-sonnet-4-6",
            "claude-haiku-4-5",
            "gpt-5",
            "",
        ] {
            assert!(has_tool_search(name), "{name}");
        }
    }

    #[test]
    fn tool_search_limits_on_shared_tools() {
        // Exercise limits from Cron-only rows with a query that has local hits.
        let pool = TOOLS
            .into_iter()
            .filter(|t| deferred(t.name))
            .collect::<Vec<_>>();
        for (input, count) in [
            (r#"{"query":"web","max_results":"0"}"#, 0),
            (r#"{"query":"web","max_results":100}"#, 2),
            (r#"{"query":"web","max_results":1e2}"#, 2),
            (r#"{"query":"web","foo":1}"#, 2),
            (r#"{"query":"fetch +web +search"}"#, 1),
        ] {
            let call = ToolUse {
                id: "id".into(),
                name: SPEC.name.into(),
                input: serde_json::from_str(input).unwrap(),
            };
            assert_eq!(find(&call, &pool, &[]).unwrap().len(), count, "{input}");
        }
    }

    #[test]
    fn tool_search_query_edges() {
        for (query, hit) in [
            (" webfetch ", true),
            ("select:WebFetch\n", false),
            ("select:WebFetch\r", false),
            ("select:WebFetch\u{2028}", false),
            ("select:WebFetch\u{2029}", false),
            ("select:WebFetch,\u{85}", true),
            ("select:WebFetch\u{85}", false),
            ("\u{feff}WebFetch", true),
            ("select:WebFetch\t", true),
        ] {
            let call = ToolUse {
                id: "id".into(),
                name: SPEC.name.into(),
                input: json!({"query":query,"max_results":0})
                    .as_object()
                    .unwrap()
                    .clone(),
            };
            assert_eq!(
                find(&call, &TOOLS, &[]).unwrap().len(),
                usize::from(hit),
                "{query:?}"
            );
        }
    }

    /// fixtures/context/bg-output-search-print.json: of the four names, only KillShell selects a
    /// tool, TaskStop, for a Model the Task tools are not offered to.
    #[test]
    fn kill_shell_selects_task_stop() {
        let pool = TOOLS
            .into_iter()
            .filter(|t| deferred(t.name) && !super::super::tasks::is_task(t.name))
            .collect::<Vec<_>>();
        let call = ToolUse {
            id: "id".into(),
            name: SPEC.name.into(),
            input: json!({"query":"select:TaskOutput,BashOutput,KillShell,TaskGet"})
                .as_object()
                .unwrap()
                .clone(),
        };
        let hits = find(&call, &pool, &[]).unwrap();
        assert_eq!(
            hits.iter().map(|t| t.name).collect::<Vec<_>>(),
            ["TaskStop"]
        );
    }

    /// fixtures/context/tool-search-queries-print.json, on Ryuzi's own deferred tools, the Cron
    /// tools among them, in the order a request's pool holds them.
    #[test]
    fn tool_search_queries() {
        let mut pool = TOOLS
            .into_iter()
            .filter(|t| deferred(t.name))
            .collect::<Vec<_>>();
        pool.sort_by_key(|t| t.name);
        let two = "CronDelete,CronList";
        let issue = "InputValidationError: ToolSearch failed due to the following issue:\n";
        let cases = [
            (json!({"query":"notebook jupyter"}),Ok("NotebookEdit")),
            (json!({"query":"+cron create"}),Ok("CronCreate,CronDelete,CronList")),
            (json!({"query":"+zebra create"}),Ok("")),
            (json!({"query":"webfetch"}),Ok("WebFetch")),
            (json!({"query":"SeLeCt:WebFetch, notebookedit ,NotebookEdit"}),Ok("WebFetch,NotebookEdit")),
            (json!({"query":""}),Ok("")),
            (json!({"query":"cron"}),Ok("CronDelete,CronList,CronCreate")),
            (json!({"query":"cron","max_results":0}),Ok("")),
            (json!({"query":"cron","max_results":-1}),Ok(two)),
            (json!({"query":"cron","max_results":1.5}),Ok("CronDelete")),
            (json!({"query":"cron","max_results":2}),Ok(two)),
            (json!({"query":"cron","max_results":"2"}),Ok(two)),
            (json!({}),Err(format!("{issue}The required parameter `query` is missing"))),
            (json!({"query":5}),Err(format!("{issue}The parameter `query` type is expected as `string` but provided as `number`"))),
        ];
        for (input, expected) in cases {
            let call = ToolUse {
                id: "id".into(),
                name: "ToolSearch".into(),
                input: input.as_object().unwrap().clone(),
            };
            let actual = find(&call, &pool, &[])
                .map(|hits| hits.iter().map(|t| t.name).collect::<Vec<_>>().join(","));
            assert_eq!(actual, expected.map(str::to_owned), "{input}");
        }
    }
}
