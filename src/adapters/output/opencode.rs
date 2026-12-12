//! A keyless Zen request always uses Ryuzi's own identity and the public free catalog.
pub(super) mod responses;

pub(super) const CODEX_BASE: &str = "https://chatgpt.com/backend-api/codex";
/// The Codex client identity the backend requires on subscription requests.
pub(super) const CODEX_VERSION: &str = "0.167.1";

/// The User-Agent a Codex client sends: originator and version, then the
/// host platform and architecture in parentheses, as the real client does.
pub(super) fn codex_user_agent() -> String {
    let os = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "x86",
        other => other,
    };
    format!("codex_cli_rs/{CODEX_VERSION} ({os}; {arch})")
}

use super::{anthropic::Anthropic, catalog, openai::OpenAi};
use crate::application::{
    chat::{Catalog, Credential, Delta, Provider, Request},
    retry::Interrupt,
};
use crate::domain::turn::{Event, Reply, TurnError};

pub struct OpenCode;
impl OpenCode {
    pub const ID: &'static str = "opencode-free";
}
impl Provider for OpenCode {
    fn id(&self) -> &str {
        Self::ID
    }
    fn name(&self) -> &str {
        "OpenCode Free"
    }
    fn unread(&self) -> Option<&[String]> {
        Some(&[])
    }
    fn connect(&self, _: &Credential) -> Result<Catalog, String> {
        Ok(Catalog {
            models: Some(vec![]),
            default: None,
        })
    }
    fn stream(
        &self,
        request: &Request,
        _: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        let models = catalog::free_models();
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        let models = models.map_err(TurnError::Invalid)?;
        let format = models
            .iter()
            .find(|(id, _)| *id == request.model)
            .map(|(_, format)| format.as_str());
        let public = Credential::api_key("public");
        match format {
            Some("chat") => OpenAi::new(|key| {
                (key == "OPENAI_BASE_URL").then(|| "https://opencode.ai/zen/v1".into())
            })
            .stream(request, &public, delta, event, interrupt),
            Some("messages") => Anthropic::new(|key| {
                (key == "ANTHROPIC_BASE_URL").then(|| "https://opencode.ai/zen".into())
            })
            .stream(request, &public, delta, event, interrupt),
            Some("responses") => {
                responses::send(responses::Access::Zen, request, delta, event, interrupt)
            }
            _ => Err(TurnError::Invalid(
                "The model is not listed as free with a known protocol by OpenCode Zen.".into(),
            )),
        }
    }
}
