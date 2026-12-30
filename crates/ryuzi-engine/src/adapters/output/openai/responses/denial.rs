//! Answers the ChatGPT subscription's first-party client types and never sends again: an
//! unavailable model, a denied workspace and a demand for a stronger session.
use base64::{engine::general_purpose::STANDARD, Engine};

use super::super::MODEL_NOT_FOUND;
use super::{limits::bounded, Access, Answer, Value};

/// The longest `x-error-json` value that is decoded.
const MAX_HEADER: usize = 4096;

enum Denial {
    Model,
    Workspace,
    Session,
}

/// Fills the answer when the reply is one of the typed denials, and says whether it is. Such an
/// answer is final whatever the reply's retry headers say, and it refuses no account.
pub(super) fn typed(
    header: Option<&str>,
    body: &Value,
    access: Access<'_>,
    model: &str,
    answer: &mut Answer,
) -> bool {
    let Access::Codex(credential, _) = access else {
        return false;
    };
    let Some(denial) = denial(answer.status, header, body) else {
        return false;
    };
    let account = credential
        .account_label
        .as_deref()
        .map(|label| bounded(label, access))
        .filter(|label| !label.trim().is_empty())
        .map_or_else(
            || "This Codex subscription account".to_owned(),
            |label| format!("Codex subscription account {label}"),
        );
    let (kind, message) = match denial {
        Denial::Model => (
            MODEL_NOT_FOUND,
            format!(
                "{account} cannot use the selected model ({}). It may not exist or the account \
                 may not have access to it. Choose another model.",
                bounded(model, access)
            ),
        ),
        Denial::Workspace => (
            "workspace_access_denied",
            format!(
                "{account} is not allowed to use Codex in its ChatGPT workspace. Ask the \
                 workspace's administrator for access, or sign in again and choose another \
                 workspace."
            ),
        ),
        Denial::Session => (
            "strong_session_required",
            format!(
                "{account} needs a stronger sign-in. Sign in again with a passkey or SSO, then \
                 retry."
            ),
        ),
    };
    answer.kind = Some(kind.into());
    answer.message = message;
    answer.should_retry = Some("false".into());
    answer.account_refused = false;
    true
}

fn denial(status: u16, header: Option<&str>, body: &Value) -> Option<Denial> {
    let error_code = body["error"]["code"].as_str();
    if matches!(status, 400 | 403 | 404) && error_code == Some(MODEL_NOT_FOUND) {
        return Some(Denial::Model);
    }
    if status != 403 {
        return None;
    }
    // A code of the body outranks the header's, also when it is none of the known ones.
    let code = match body["detail"]["code"].as_str().or(error_code) {
        Some(code) => code.to_owned(),
        None => header_code(header?)?,
    };
    match code.as_str() {
        "invalid_workspace_selected" | "codex_workspace_access_denied" => Some(Denial::Workspace),
        "daybreak_red_strong_session_required" => Some(Denial::Session),
        _ => None,
    }
}

/// `error.code` of the JSON text the header holds in base64.
fn header_code(header: &str) -> Option<String> {
    if header.len() > MAX_HEADER {
        return None;
    }
    let json: Value = serde_json::from_slice(&STANDARD.decode(header).ok()?).ok()?;
    json["error"]["code"].as_str().map(str::to_owned)
}
