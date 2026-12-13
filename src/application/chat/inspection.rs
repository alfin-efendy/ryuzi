//! Counts for an explicitly submitted /context. Only conversation content is
//! counted here. Local command records never enter a request (ADR 0026).
use super::{Chat, Credential, Denied, Interrupt, Message, Provider, ToolSpec, TurnError};
use crate::domain::action::Content;
use std::sync::Arc;

pub struct Inspection {
    provider: Option<(Arc<dyn Provider>, Credential)>,
    model: String,
    messages: String,
    system: Vec<String>,
    tools: Vec<ToolSpec>,
}

pub struct Counts {
    pub estimated: bool,
    pub system: u64,
    pub messages: u64,
    pub tools: u64,
    pub files: Vec<u64>,
}

impl Chat {
    pub fn inspection(&self) -> Result<Inspection, Denied> {
        let provider = match self.active() {
            None => None,
            Some(_) if self.combo.is_some() && self.history().is_empty() => None,
            Some(active) if self.history().is_empty() => Some(self.route(&active.provider)?),
            Some(active) => {
                let helper = self.helper(&active.provider)?;
                Some((helper.provider, helper.credential))
            }
        };
        Ok(Inspection {
            provider,
            model: self.model_id().unwrap_or_default().to_owned(),
            messages: self
                .history()
                .iter()
                .map(text)
                .collect::<Vec<_>>()
                .join("\n"),
            system: self
                .context
                .system
                .iter()
                .map(|block| block.text.clone())
                .collect(),
            tools: self.tools.clone(),
        })
    }
}

fn text(message: &Message) -> String {
    match message {
        Message::Command { metadata, body, .. } => format!("{metadata}\n{body}"),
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
    pub fn count(&self, files: &[String], stop: &Interrupt) -> Result<Counts, TurnError> {
        let mut estimated = false;
        let mut count = |text: &str, tools: &[ToolSpec]| -> Result<u64, TurnError> {
            if stop.is_set() {
                return Err(TurnError::Interrupted);
            }
            if let Some((provider, key)) = &self.provider {
                if let Some(tokens) = provider.count_tokens(&self.model, text, tools, key, stop)? {
                    return Ok(tokens);
                }
            }
            estimated = true;
            let schemas: usize = tools
                .iter()
                .map(|tool| tool.name.len() + tool.description.len() + tool.schema.len())
                .sum();
            Ok((text.len() + schemas).div_ceil(4) as u64)
        };
        let messages = if self.messages.is_empty() {
            0
        } else {
            count(&self.messages, &[])?
        };
        let mut system = 0u64;
        for section in &self.system {
            system = system.saturating_add(count(section, &[])?);
        }
        let files = files
            .iter()
            .map(|file| count(file, &[]))
            .collect::<Result<Vec<_>, _>>()?;
        let tools = if self.tools.is_empty() {
            0
        } else {
            let baseline = count("foo", &[])?;
            count("foo", &self.tools)?.saturating_sub(baseline)
        };
        Ok(Counts {
            estimated,
            system,
            messages,
            tools,
            files,
        })
    }
}
