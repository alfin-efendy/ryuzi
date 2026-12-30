//! Counts for an explicitly submitted /context. Only conversation content is
//! counted here. Local command records never enter a request (ADR 0026).
use super::{Chat, Credential, Denied, Interrupt, Message, Provider, ToolSpec, TurnError};
use crate::domain::action::Content;
use std::sync::{Arc, Mutex};

pub struct Inspection {
    provider: Option<(Arc<dyn Provider>, Credential)>,
    model: String,
    messages: Vec<Message>,
    system: Vec<String>,
    tools: Vec<ToolSpec>,
    cache: Cache,
}

/// Only the last set of fixed inputs is cached. History is counted afresh after
/// checking the Session's transfer gate, even when expanding the previous view.
pub(super) type Cache = Arc<Mutex<Option<(Inputs, Counts)>>>;

#[derive(PartialEq, Eq)]
pub(super) struct Inputs {
    model: String,
    route: Option<(String, &'static str)>,
    system: Vec<String>,
    files: Vec<String>,
    tools: Vec<ToolSpec>,
}

#[derive(Clone)]
pub struct Counts {
    pub limits: super::ModelLimits,
    pub estimated: bool,
    pub system: u64,
    pub messages: u64,
    pub tools: u64,
    pub files: Vec<u64>,
}

impl Chat {
    pub fn inspection(&self) -> Result<Inspection, Denied> {
        let (provider, messages) = match self.active() {
            None => {
                // No destination yet: only reasoning without an origin is certain to be left out.
                let mut messages = self.history().to_vec();
                super::retain_reasoning(&mut messages, |_| true);
                (None, messages)
            }
            Some(_) if self.combo.is_some() && self.history().is_empty() => (None, Vec::new()),
            Some(_) => {
                let helper = self.history_request(self.session.context_model()?)?;
                let mut messages = helper.request.messages;
                let origin = super::reasoning_origin(
                    &*helper.provider,
                    &helper.credential,
                    &helper.request.model,
                );
                super::retain_reasoning(&mut messages, |source| source == &origin);
                (Some((helper.provider, helper.credential)), messages)
            }
        };
        Ok(Inspection {
            provider,
            model: self.model_id().unwrap_or_default().to_owned(),
            messages,
            system: self
                .context
                .system
                .iter()
                .map(|block| block.text.clone())
                .collect(),
            tools: self.offered(),
            cache: self.inspection_cache.clone(),
        })
    }
}

pub(super) fn text(message: &Message) -> String {
    match message {
        Message::ExpandedPrompt { metadata, body, .. } => format!("{metadata}\n{body}"),
        Message::Summary(s) | Message::User(s) | Message::Assistant(s) | Message::System(s) => {
            s.clone()
        }
        Message::UserBlocks(blocks) | Message::AssistantBlocks(blocks) => blocks
            .iter()
            .map(|block| match block {
                Content::Text(s) => s.clone(),
                Content::Thinking { thinking, .. } => thinking.clone(),
                Content::ToolUse(call) => format!(
                    "{} {}",
                    call.name,
                    serde_json::Value::Object(call.input.clone())
                ),
                Content::ToolResult(result) => result.content.clone(),
                Content::Image(_) => String::new(),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Message::Attached(files) => files
            .iter()
            .map(|file| file.result())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

impl Inspection {
    pub fn count(self, files: Vec<String>, stop: &Interrupt) -> Result<Counts, TurnError> {
        // Fixed token counts can be reused across accounts. Limits cannot.
        let limits = self
            .provider
            .as_ref()
            .map(|(p, key)| p.model_limits(&self.model, key))
            .unwrap_or_default();
        let route = self
            .provider
            .as_ref()
            .map(|(p, key)| (p.id().to_owned(), key.method()));
        let inputs = Inputs {
            model: self.model,
            route,
            system: self.system,
            files,
            tools: self.tools,
        };
        let mut estimated = false;
        let mut count_messages =
            |messages: &[Message], tools: &[ToolSpec]| -> Result<u64, TurnError> {
                if stop.is_set() {
                    return Err(TurnError::Interrupted);
                }
                if let Some((provider, key)) = &self.provider {
                    if let Some(tokens) =
                        provider.count_tokens(&inputs.model, messages, tools, key, stop, None)?
                    {
                        return Ok(tokens);
                    }
                }
                estimated = true;
                let schemas: usize = tools
                    .iter()
                    .map(|tool| tool.name.len() + tool.description.len() + tool.schema.len())
                    .sum();
                let body = messages.iter().map(text).collect::<Vec<_>>().join("\n");
                Ok((body.len() + schemas).div_ceil(4) as u64)
            };
        let messages = if self.messages.is_empty() {
            0
        } else {
            count_messages(&self.messages, &[])?
        };
        if let Some((_, cached)) = self
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .filter(|(key, _)| key == &inputs)
        {
            return Ok(Counts {
                limits,
                messages,
                ..cached.clone()
            });
        }
        let mut count =
            |s: &str, tools: &[ToolSpec]| count_messages(&[Message::User(s.to_owned())], tools);
        let mut system = 0u64;
        for section in &inputs.system {
            system = system.saturating_add(count(section, &[])?);
        }
        let files = inputs
            .files
            .iter()
            .map(|file| count(file, &[]))
            .collect::<Result<Vec<_>, _>>()?;
        let mut tools = 0;
        if !inputs.tools.is_empty() {
            let baseline = count("foo", &[])?;
            tools = count("foo", &inputs.tools)?.saturating_sub(baseline);
        }
        let counts = Counts {
            limits,
            estimated,
            system,
            messages,
            tools,
            files,
        };
        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((inputs, counts.clone()));
        Ok(counts)
    }
}
