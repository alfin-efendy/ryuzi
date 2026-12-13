//! A search approved for the Anthropic responder (ADR 0053).
use crate::domain::action::{ToolResult, ToolUse};
use crate::domain::permission::Grant;
use crate::domain::turn::{Reply, TurnError};

use super::{Cancel, HelperRequest, Report, REJECTED};

#[derive(Clone, Copy)]
pub struct Search<'a> {
    pub query: &'a str,
    pub domains: Option<Domains<'a>>,
}

#[derive(Clone, Copy)]
pub struct Domains<'a> {
    pub field: &'static str,
    pub names: &'a [serde_json::Value],
}

impl<'a> Search<'a> {
    pub(super) fn parse(call: &'a ToolUse) -> Option<Self> {
        let query = call.text("query")?;
        if query.trim().is_empty() || query.chars().any(char::is_control) {
            return None;
        }
        let mut domains = None;
        for field in ["allowed_domains", "blocked_domains"] {
            if let Some(values) = call.input.get(field) {
                let names = values.as_array()?;
                if domains.is_some()
                    || names.is_empty()
                    || names.iter().any(|v| {
                        v.as_str().is_none_or(|s| {
                            s.is_empty()
                                || s.contains(['/', '\\', ':'])
                                || s.chars().any(|c| c.is_whitespace() || c.is_control())
                        })
                    })
                {
                    return None;
                }
                domains = Some(Domains { field, names });
            }
        }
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
    let reply = send(HelperRequest::WebSearch(search));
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
            Report::Ran { grant, shell: None },
        )
    };
    let reply = match reply {
        Ok(reply) if !reply.text.is_empty() => reply,
        Err(TurnError::Interrupted) => return rejected(),
        _ => return failure(),
    };
    let text=format!(
        "Web search results for query: \"{}\"\n\n{}\n\n\nREMINDER: You MUST include the sources above in your response to the user using markdown hyperlinks.",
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
