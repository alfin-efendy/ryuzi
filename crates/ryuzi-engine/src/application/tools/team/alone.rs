//! A teammate launched alone, with no lead in its process (F12 R63;
//! fixtures/background/teammate-alone-print.json): what its conversation is told, what it may not
//! do, and the messages it leaves in its team's inbox files. It reads no inbox: the lead's side
//! of the handshake is not here (a-mailbox).

use std::fmt;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value};

use super::{cut, message_id, timestamp, ROUTED};
use crate::application::tools::{Actions, Effects, ToolSpec};
use crate::domain::context::Context;
use crate::domain::teammate::Identity;

/// Where the files of a team are.
pub trait Files: fmt::Debug + Send + Sync {
    /// The team's configuration file, which names its members, as a conversation is told it.
    fn config(&self, team: &str) -> String;

    /// Adds `message` to the inbox of the member `to` of `team`.
    fn post(&self, team: &str, to: &str, message: &Value) -> io::Result<()>;
}

/// The teammate a Session's process is.
#[derive(Debug, Clone)]
pub struct Alone {
    pub identity: Identity,
    pub files: Arc<dyn Files>,
}

/// What follows the main prompt: Ryuzi's own words (ADR 0025) for the facts of the comparator's
/// teammate section (a-all).
const ADDENDUM: &str = "# Agent Teammate Communication

You are running as one agent of a team. The others do not see the text you write: the only way to tell, ask or answer a teammate is a SendMessage call with `to: \"<name>\"`, that teammate's name.

The user mostly talks with the team lead. The team coordinates its work through its task list and through messages between teammates.";

/// What the Agent tool's description ends with (a-all, a-spawn).
const NAMELESS: &str = "- Leave `name` out: a teammate cannot start teammates of its own.";

impl Alone {
    /// The team block of the main conversation's system message, in Ryuzi's own words for the
    /// comparator's facts (a-all, `teamBlock`).
    fn coordination(&self) -> String {
        let name = &self.identity.name;
        let config = self.files.config(&self.identity.team);
        format!(
            "# Team Coordination

This session runs you as a teammate of an agent team.

- Your name: {name}
- Team config: {config} (read it to learn your teammates' names)
- The team lead is called \"team-lead\": send it your updates and tell it when you finish.

Address a teammate that is still running by its name; an agentId from a launch result is only for resuming a background agent that has already finished. A SendMessage input looks like this:

```json
{{
  \"to\": \"team-lead\",
  \"message\": \"What you have to say\",
  \"summary\": \"A preview of a few words\"
}}
```"
        )
    }

    /// Leaves `text` from `from` in the inbox of the member `to` and gives the routing
    /// SendMessage's answer tells (a-send, a-recipients, a-odd-names).
    pub(crate) fn post(
        &self,
        from: &str,
        to: &str,
        summary: Option<&str>,
        text: &str,
    ) -> io::Result<(Value, String)> {
        let colour = self.identity.colour.as_deref();
        let id = message_id();
        let mut entry = Map::new();
        entry.insert("from".into(), from.into());
        entry.insert("text".into(), text.into());
        if let Some(summary) = summary {
            entry.insert("summary".into(), summary.into());
        }
        entry.insert("timestamp".into(), timestamp().into());
        if let Some(colour) = colour {
            entry.insert("color".into(), colour.into());
        }
        entry.insert("msgV".into(), 1.into());
        entry.insert("msg_id".into(), id.clone().into());
        entry.insert("type".into(), "message".into());
        entry.insert("read".into(), false.into());
        self.files
            .post(&self.identity.team, to, &Value::Object(entry))?;
        let mut routing = Map::new();
        routing.insert("sender".into(), from.into());
        if let Some(colour) = colour {
            routing.insert("senderColor".into(), colour.into());
        }
        routing.insert("target".into(), format!("@{to}").into());
        if let Some(summary) = summary {
            routing.insert("summary".into(), summary.into());
        }
        routing.insert("content".into(), cut(text, ROUTED).into());
        Ok((Value::Object(routing), id))
    }
}

/// The Agent tool `spec` as a teammate is offered it. Each description is made once.
pub(crate) fn nameless(spec: ToolSpec) -> ToolSpec {
    static MADE: Mutex<Vec<(&str, &str)>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    let description = match made.iter().find(|(from, _)| *from == spec.description) {
        Some((_, description)) => *description,
        None => {
            let description: &str =
                Box::leak(format!("{}\n{NAMELESS}", spec.description).into_boxed_str());
            made.push((spec.description, description));
            description
        }
    };
    ToolSpec {
        description,
        ..spec
    }
}

impl<E: Effects> Actions<E> {
    /// Makes this Session's main conversation the teammate `alone`, which was launched without a
    /// lead: once its agent types are enabled and its main agent is chosen, since the sub-agents
    /// get neither the teammate section nor the team block (a-spawn).
    pub fn join_alone(&mut self, context: &mut Context, alone: Alone) {
        self.judged().team_block = Some(alone.coordination());
        context.append_to_system(ADDENDUM);
        self.agents.alone = Some(alone);
    }
}
