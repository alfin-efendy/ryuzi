//! A web search released by explicit consent (ADR 0053).
use crate::application::retry::Interrupt;
use crate::domain::action::{ToolResult, ToolUse};
use crate::domain::permission::Grant;

use super::{Cancel, Report, REJECTED};

pub struct Search<'a> {
    pub query: &'a str,
    pub domains: Option<Domains<'a>>,
}

pub enum Domains<'a> {
    Allowed(Vec<&'a str>),
    Blocked(Vec<&'a str>),
}

impl<'a> Search<'a> {
    pub fn parse(call: &'a ToolUse) -> Option<Self> {
        let query = call.text("query")?;
        if query.trim().is_empty() || query.chars().any(char::is_control) {
            return None;
        }
        let names = |input: &'a serde_json::Value| {
            let values = input.as_array()?;
            if values.is_empty() {
                return None;
            }
            values
                .iter()
                .map(|v| {
                    v.as_str().filter(|s| {
                        !s.is_empty()
                            && !s.contains(['/', '\\', ':', ','])
                            && !s.chars().any(|c| c.is_whitespace() || c.is_control())
                    })
                })
                .collect::<Option<Vec<_>>>()
        };
        let domains = match (
            call.input.get("allowed_domains"),
            call.input.get("blocked_domains"),
        ) {
            (Some(_), Some(_)) => return None,
            (Some(entries), None) => Some(Domains::Allowed(names(entries)?)),
            (None, Some(entries)) => Some(Domains::Blocked(names(entries)?)),
            (None, None) => None,
        };
        Some(Self { query, domains })
    }
}

pub const LIMIT: usize = 8;
pub const DESTINATION: &str = "Exa (mcp.exa.ai)";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Service {
    #[default]
    Exa,
    Off,
}

#[derive(Debug)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub published: Option<String>,
    pub text: Option<String>,
}

fn results(mut hits: Vec<Hit>) -> String {
    hits.truncate(LIMIT);
    if hits.is_empty() {
        return "No results were found.".into();
    }
    let links: Vec<_> = hits
        .iter()
        .map(|hit| {
            serde_json::json!({
                "title":hit.title, "url":hit.url
            })
        })
        .collect();
    let mut text = format!("Links: {}", serde_json::Value::Array(links));
    for hit in hits {
        text.push_str("\n\n");
        if !hit.title.is_empty() {
            text.push_str(&hit.title);
            text.push('\n');
        }
        text.push_str(&hit.url);
        if let Some(date) = hit.published {
            text.push('\n');
            text.push_str(&date);
        }
        if let Some(body) = hit.text {
            text.push('\n');
            text.extend(body.chars().take(2000));
        }
    }
    text
}

pub(super) fn run(
    call: &ToolUse,
    grant: Grant,
    cancel: &Cancel,
    send: impl FnOnce(&Search<'_>, &Interrupt) -> Result<Vec<Hit>, String>,
) -> (ToolResult, Report) {
    let search = Search::parse(call).expect("the checked WebSearch input");
    let rejected = || (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
    if cancel.is_cancelled() {
        return rejected();
    }
    let reply = send(&search, &cancel.interrupt);
    if cancel.is_cancelled() {
        return rejected();
    }
    match reply {
        Ok(hits) => {
            let text = format!(
                "Web search results for query: \"{}\"\n\n{}\n\n\nREMINDER: You MUST include the sources \
                 above in your response to the user using markdown hyperlinks.",
                search.query, results(hits)
            );
            (
                ToolResult::ran(&call.id, text, None),
                Report::Searched { grant, requests: 1 },
            )
        }
        Err(message) => (
            ToolResult::ran(&call.id, message, Some(true)),
            Report::Ran {
                grant,
                shell: None,
                change: None,
            },
        ),
    }
}

#[test]
fn cancelling_a_dispatched_search_refuses_its_result() {
    use crate::domain::action::Outcome;
    use crate::domain::permission::Source;

    let call = ToolUse {
        id: "toolu_search".into(),
        name: "WebSearch".into(),
        input: serde_json::json!({"query":"garden birds"})
            .as_object()
            .unwrap()
            .clone(),
    };
    let cancel = Cancel::default();
    let (result, report) = run(
        &call,
        Grant::Rule(Source::Session),
        &cancel,
        |search, interrupt| {
            // Owner decision 2026-12-14 dispatches to the service with the Turn interrupt.
            assert_eq!(search.query, "garden birds");
            interrupt.set();
            Err("Cancelled.".into())
        },
    );
    assert_eq!(report, Report::Rejected);
    assert_eq!(result.tool_use_id, call.id);
    assert_eq!(result.outcome, Outcome::NotRun);
    assert!(!Cancel::default().is_cancelled());
}

#[test]
fn websearch_frame_limits_results_and_cuts_text_at_characters() {
    let hits = (0..10)
        .map(|n| Hit {
            title: format!("Title {n}"),
            url: format!("https://example.org/{n}"),
            published: None,
            text: Some("é".repeat(2001)),
        })
        .collect();
    let answer = results(hits);
    assert!(answer.contains("Title 7"));
    assert!(!answer.contains("Title 8"));
    assert_eq!(answer.matches('é').count(), 8 * 2000);
    assert_eq!(results(Vec::new()), "No results were found.");
}
