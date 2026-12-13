//! A search approved for the Anthropic responder (ADR 0053).
use crate::domain::action::{ToolResult, ToolUse};
use crate::domain::permission::Grant;
use crate::domain::turn::{Reply, TurnError};

use super::{Cancel, HelperRequest, Report, REJECTED};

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

pub(super) fn run(
    call: &ToolUse,
    grant: Grant,
    cancel: &Cancel,
    send: impl FnOnce(HelperRequest<'_>) -> Result<Reply, TurnError>,
) -> (ToolResult, Report) {
    let search = Search::parse(call).expect("the checked WebSearch input");
    let rejected = || (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
    if cancel.is_cancelled() {
        return rejected();
    }
    let reply = send(HelperRequest::WebSearch(&search));
    if cancel.is_cancelled() {
        return rejected();
    }
    let failure = || {
        (
            ToolResult::ran(
                &call.id,
                "WebSearch requires a successful search from the active Anthropic Model."
                    .to_owned(),
                Some(true),
            ),
            Report::Ran {
                grant,
                shell: None,
                change: None,
            },
        )
    };
    let reply = match reply {
        Ok(reply) if !reply.text.is_empty() => reply,
        Err(TurnError::Interrupted) => return rejected(),
        _ => return failure(),
    };
    let text = format!(
        "Web search results for query: \"{}\"\n\n{}\n\n\nREMINDER: You MUST include the sources \
         above in your response to the user using markdown hyperlinks.",
        search.query, reply.text
    );
    (
        ToolResult::ran(&call.id, text, None),
        Report::Searched {
            grant,
            requests: reply.usage.web_search_requests,
        },
    )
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
    let (result, report) = run(&call, Grant::Rule(Source::Session), &cancel, |request| {
        assert!(
            matches!(request, HelperRequest::WebSearch(search) if search.query == "garden birds")
        );
        cancel.cancel();
        Err(TurnError::Interrupted)
    });
    assert_eq!(report, Report::Rejected);
    assert_eq!(result.tool_use_id, call.id);
    assert_eq!(result.outcome, Outcome::NotRun);
    assert!(!Cancel::default().is_cancelled());
}
