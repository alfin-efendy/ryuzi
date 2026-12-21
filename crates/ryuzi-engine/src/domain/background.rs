//! The decisions of a background Session's launch that need no I/O (ADR 0089): how a cold
//! background service starts, a Session's short id, the launch request a Client hands the service
//! and the durable job record the service keeps for it.

use serde_json::{json, Value};

/// How the first `--bg` of a profile starts the background service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColdStart {
    /// A service that lives only while it serves background Sessions.
    Transient,
    /// Offer to install a persistent service first.
    Ask,
}

/// `RYUZI_DAEMON_COLD_START` when it is `transient` or `ask`, then the `daemonColdStart` setting,
/// then transient: the order of the reference's `Psi` (chunk-5kmbjrwz.js), in which any other
/// value of the variable is passed over and only a setting of `ask` asks.
pub fn cold_start(variable: Option<&str>, setting: Option<&str>) -> ColdStart {
    match (variable, setting) {
        (Some("transient"), _) => ColdStart::Transient,
        (Some("ask"), _) | (_, Some("ask")) => ColdStart::Ask,
        _ => ColdStart::Transient,
    }
}

/// The short id of the Session `session_id` names: its first 8 characters, which `--bg` prints
/// and the job's folder is named by (fixtures/background/bg-launch-piped.json, `shortId`).
pub fn short_id(session_id: &str) -> &str {
    session_id.get(..8).unwrap_or(session_id)
}

/// The detail of a job started without a prompt (chunk-fhsb242g.js).
pub const IDLE_DETAIL: &str = "(idle — send a prompt to start)";
/// The detail of a job whose Session is starting its first Turn.
const STARTING_DETAIL: &str = "starting…";

/// A Client's request that the background service start a Session: its id, its Workspace, the
/// prompt of its first Turn, if any, and the Session options it starts with, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub session_id: String,
    pub workspace: String,
    pub prompt: Option<String>,
    pub options: Vec<String>,
    /// When the Client made the request, in milliseconds since the epoch.
    pub created_at: u64,
}

impl Launch {
    pub fn short(&self) -> &str {
        short_id(&self.session_id)
    }

    /// The arguments the Session's process starts with: its id, its options and its prompt. A
    /// prompt that starts like an option follows `--`, so the Session's process takes it as the
    /// prompt and never as an option.
    pub fn arguments(&self) -> Vec<String> {
        let mut arguments = vec!["--session-id".to_owned(), self.session_id.clone()];
        arguments.extend(self.options.iter().cloned());
        if let Some(prompt) = &self.prompt {
            if prompt.starts_with('-') {
                arguments.push("--".to_owned());
            }
            arguments.push(prompt.clone());
        }
        arguments
    }

    /// The request as the control pipe carries it.
    pub fn to_json(&self) -> Value {
        json!({
            "proto": 1,
            "short": self.short(),
            "sessionId": self.session_id,
            "cwd": self.workspace,
            "prompt": self.prompt,
            "options": self.options,
            "createdAt": self.created_at,
            "source": "shell",
        })
    }

    /// The request `value` carries, or why the service refuses it.
    pub fn from_json(value: &Value) -> Result<Launch, String> {
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        let session_id = text("sessionId").filter(|id| is_session_id(id));
        let Some(session_id) = session_id else {
            return Err("the request names no valid session id".into());
        };
        if value["proto"] != 1 || text("short").as_deref() != Some(short_id(&session_id)) {
            return Err("the request's protocol or short id does not match".into());
        }
        let workspace = text("cwd")
            .filter(|cwd| !cwd.is_empty())
            .ok_or("the request names no working directory")?;
        let prompt = match &value["prompt"] {
            Value::Null => None,
            Value::String(prompt) => Some(prompt.clone()),
            _ => return Err("the request's prompt is not text".into()),
        };
        let options = match value["options"].as_array() {
            Some(options) => options
                .iter()
                .map(|option| option.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or("the request's options are not text")?,
            None => return Err("the request has no options list".into()),
        };
        Ok(Launch {
            session_id,
            workspace,
            prompt,
            options,
            created_at: value["createdAt"].as_u64().unwrap_or_default(),
        })
    }

    /// The durable record of the job the service accepted at `now`: its id, its Session, its
    /// Workspace, its times and its state. A job without a prompt waits idle for one.
    pub fn job(&self, now: u64) -> Value {
        let idle = self.prompt.is_none();
        json!({
            "short": self.short(),
            "sessionId": self.session_id,
            "resumeSessionId": self.session_id,
            "daemonShort": self.short(),
            "cwd": self.workspace,
            "template": "bg",
            "backend": "daemon",
            "intent": self.prompt.as_deref().unwrap_or_default(),
            "name": null,
            "state": "working",
            "detail": if idle { IDLE_DETAIL } else { STARTING_DETAIL },
            "tempo": if idle { "blocked" } else { "active" },
            "createdAt": self.created_at,
            "updatedAt": now,
        })
    }
}

/// Whether `value` is a Session id: a UUID in lowercase hexadecimal digits.
fn is_session_id(value: &str) -> bool {
    let lengths: Vec<usize> = value.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12]
        && value
            .chars()
            .all(|c| c == '-' || c.is_ascii_digit() || ('a'..='f').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// chunk-5kmbjrwz.js `Psi`: the variable's two values win over the setting, any other value
    /// of it leaves the setting in force, and only a setting of `ask` asks.
    #[test]
    fn the_variable_comes_before_the_setting_and_transient_is_the_default() {
        assert_eq!(cold_start(None, None), ColdStart::Transient);
        assert_eq!(cold_start(Some("ask"), Some("transient")), ColdStart::Ask);
        assert_eq!(
            cold_start(Some("transient"), Some("ask")),
            ColdStart::Transient
        );
        assert_eq!(cold_start(Some("persistent"), Some("ask")), ColdStart::Ask);
        assert_eq!(cold_start(Some(""), None), ColdStart::Transient);
        assert_eq!(cold_start(None, Some("ask")), ColdStart::Ask);
        assert_eq!(cold_start(None, Some("transient")), ColdStart::Transient);
        assert_eq!(cold_start(None, Some("never")), ColdStart::Transient);
    }

    fn launch(prompt: Option<&str>) -> Launch {
        Launch {
            session_id: "0c12c12c-1111-4222-8333-c12c12c00001".into(),
            workspace: r"D:\probe root\ws".into(),
            prompt: prompt.map(str::to_owned),
            options: vec![],
            created_at: 7,
        }
    }

    #[test]
    fn a_request_survives_the_pipe_with_its_quotes_and_spaces() {
        let sent = launch(Some(r#"Say "hello" to C:\Program Files\a & b."#));
        let received = Launch::from_json(&sent.to_json()).unwrap();
        assert_eq!(received, sent);
        assert_eq!(
            received.arguments(),
            [
                "--session-id",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                r#"Say "hello" to C:\Program Files\a & b."#
            ]
        );
    }

    #[test]
    fn a_prompt_that_looks_like_an_option_follows_a_double_dash() {
        assert_eq!(
            launch(Some("--model sonnet")).arguments(),
            [
                "--session-id",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                "--",
                "--model sonnet"
            ]
        );
        assert_eq!(launch(Some("Say -p hello.")).arguments().len(), 3);
    }

    #[test]
    fn a_request_without_a_prompt_starts_an_idle_job() {
        let request = launch(None);
        assert_eq!(request.arguments().len(), 2);
        let job = request.job(9);
        assert_eq!(job["detail"], IDLE_DETAIL);
        assert_eq!(job["intent"], "");
        assert_eq!(job["tempo"], "blocked");
        assert_eq!(job["short"], "0c12c12c");
        assert_eq!(job["updatedAt"], 9);
    }

    #[test]
    fn a_request_whose_short_id_is_not_its_sessions_is_refused() {
        let mut value = launch(Some("x")).to_json();
        value["short"] = "deadbeef".into();
        assert!(Launch::from_json(&value).is_err());
        let mut value = launch(Some("x")).to_json();
        value["sessionId"] = "0C12C12C-1111-4222-8333-C12C12C00001".into();
        assert!(Launch::from_json(&value).is_err());
    }
}
