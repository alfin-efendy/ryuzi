//! A message one agent of the conversation sends another (F12 R19): who sent it, how its recipient
//! reads it, and the Turn that one to the main conversation starts
//! (fixtures/background/sub-agent-messages-print.json and sub-agent-messages-120x40.json).

use std::path::PathBuf;
use std::time::Instant;

use super::super::{
    judged, Actions, Background, Effects, Notification, RunningShell, Step, Task, Told,
};
use super::{Inbox, Listed};
use crate::domain::agent_message;

/// The answer to a send to the main conversation, which a program parses (p-main-idle,
/// toolResult).
pub(super) const TO_MAIN: &str = "Message queued for the main conversation's next turn.";

/// Who sent a message to an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
enum By {
    /// The conversation that started it.
    Starter,
    /// The main conversation, which did not start it.
    Main,
    Agent(Author),
}

/// The sub-agent that sent a message: its agent ID, the name its call gave and its type.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Author {
    id: String,
    name: Option<String>,
    kind: String,
}

impl Author {
    /// The name its recipient knows it by, which reaches it.
    fn called(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }
}

/// A message that waits for its recipient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct Sent {
    by: By,
    text: String,
}

impl Sent {
    /// It as the recipient's next request carries it, or as the prompt its next run starts with:
    /// as written, framed in Ryuzi's words. One of the conversation is to be dealt with before the
    /// task is done (send-message-delivery-print.json, delivery); one of an agent is framed as
    /// that ([`agent_message::framed`]).
    pub(in super::super) fn framed(&self) -> String {
        let from = match &self.by {
            By::Starter => "conversation that started you",
            By::Main => "main conversation",
            By::Agent(author) => {
                return agent_message::framed(author.called(), [self.text.as_str()], true);
            }
        };
        format!(
            "The {from} sent you a message while you worked:\n{}\n\nDeal with it before you \
             finish your current task.",
            self.text
        )
    }

    /// The prompt of the run it resumes, as the records of its task give it (p-ended,
    /// taskRecords).
    pub(in super::super) fn prompt(&self) -> String {
        match &self.by {
            By::Agent(author) => agent_message::wrap(author.called(), &self.text),
            _ => self.text.clone(),
        }
    }

    /// Whom an observer of the recipient is told it came from.
    pub(in super::super) fn source(&self) -> &'static str {
        match self.by {
            By::Agent(_) => "peer",
            _ => "coordinator",
        }
    }

    /// The step that tells a Client of it as it joins the main conversation's Turn.
    pub(in super::super) fn joined(&self) -> Option<Step<'_>> {
        match &self.by {
            By::Agent(author) => Some(Step::Messaged(author.called(), &self.text)),
            _ => None,
        }
    }
}

impl Inbox {
    /// Takes the messages one agent sent in a row, the first that wait.
    fn take_senders(&self) -> Option<(Author, Vec<String>)> {
        let mut mail = self.mail();
        let first = mail.waiting.first()?.by.clone();
        let row = (mail.waiting.iter())
            .take_while(|sent| sent.by == first)
            .count();
        let texts = mail.waiting.drain(..row).map(|sent| sent.text).collect();
        match first {
            By::Agent(author) => Some((author, texts)),
            // Nothing but its sub-agents sends the main conversation one.
            _ => None,
        }
    }
}

impl<E: Effects> Actions<E> {
    /// `text` as the message of the agent whose Turn these Actions run to `to`, or, without one,
    /// to the main conversation.
    pub(super) fn sent(&self, to: Option<&Listed>, text: &str) -> Sent {
        let by = match &self.agent_owner {
            Some(own) => {
                let known = self.agents.known.sub_agents();
                let own_entry = known.into_iter().find(|agent| agent.id == own.id);
                let kind = || {
                    judged(&self.judgement)
                        .active_agent
                        .clone()
                        .unwrap_or_default()
                };
                By::Agent(match own_entry {
                    Some(agent) => Author {
                        id: agent.id,
                        name: agent.name,
                        kind: agent.kind,
                    },
                    None => Author {
                        id: own.id.clone(),
                        name: None,
                        kind: kind(),
                    },
                })
            }
            None if to.is_some_and(|to| to.parent.is_some()) => By::Main,
            None => By::Starter,
        };
        Sent {
            by,
            text: text.to_owned(),
        }
    }

    /// The messages the running tool round takes: a sub-agent's own, or the main conversation's,
    /// in the order sent.
    pub(in super::super) fn take_messages(&mut self) -> Vec<Sent> {
        match self.agent_owner {
            Some(_) => self.inbox().map(Inbox::take).unwrap_or_default(),
            None => self.agents.to_main.take(),
        }
    }

    /// The notification that starts a Turn of the main conversation with a message that waits for
    /// it, and with those the same agent sent right after it (p-main-idle, p-main-twice and
    /// p-main-two): the sender's name as its summary, its ID as the task's, and its name or type
    /// as the task's description.
    pub(in super::super) fn message_notification(&mut self) -> Option<Notification> {
        let (author, texts) = self.agents.to_main.take_senders()?;
        let texts = texts.iter().map(String::as_str);
        let prompt = agent_message::framed(author.called(), texts, false);
        let ended = Background {
            task: Task {
                id: author.id.clone(),
                file: PathBuf::new(),
            },
            call: String::new(),
            shell: RunningShell {
                id: author.id.clone(),
                description: author.name.clone().unwrap_or(author.kind.clone()),
                command: String::new(),
                started: Instant::now(),
                moved_at_timeout: None,
            },
            running: Vec::new(),
            launched: None,
            owner: None,
            mcp: None,
        };
        Some(Notification {
            told: Told::Message,
            notice: prompt.clone(),
            prompt,
            summary: author.called().to_owned(),
            code: 0,
            ended,
            agent: true,
            workflow: false,
            event: None,
        })
    }
}
