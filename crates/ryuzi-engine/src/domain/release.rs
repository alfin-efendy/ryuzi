//! When a sub-agent's requests may go to another Provider than the conversation's (ADR 0100). A
//! person's yes for that Provider, given in this Session, is the only thing that lets them: a
//! permission mode, a rule, a hook or a setting never does, and where nobody can be asked they
//! stay refused.

use std::sync::Arc;

use super::model::ModelRef;
use super::permission::Mode;

/// A Model of another Provider that a sub-agent is to run on: the Provider's name, and what the
/// call is told where nobody can be asked and where there is no access to the Provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub model: ModelRef,
    pub name: String,
    pub unanswered: String,
    pub unconnected: String,
}

/// The Model a selection names for a sub-agent: the ID its requests name and, unless the
/// conversation's own Provider serves it, where they are to go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub id: String,
    pub to: Option<Arc<Destination>>,
}

impl Picked {
    /// The Model as whoever tells of the sub-agent names it: with its Provider when that is
    /// another one than the conversation's.
    pub fn name(&self) -> String {
        match &self.to {
            Some(to) => to.model.qualified(),
            None => self.id.clone(),
        }
    }
}

impl From<String> for Picked {
    /// A Model of the conversation's own Provider.
    fn from(id: String) -> Picked {
        Picked { id, to: None }
    }
}

/// What a sub-agent's requests to a Provider need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing: they go.
    Goes,
    /// A person's answer.
    Asks,
    /// What nobody can give now: they stay refused.
    Stays,
}

/// What stands when a sub-agent is to go to a Provider: whether it is the conversation's own,
/// whether a person allowed it for this Session's sub-agents, whether a person can be asked, and
/// the Session's permission mode.
#[derive(Debug, Clone, Copy)]
pub struct Standing {
    pub own: bool,
    pub allowed: bool,
    pub person: bool,
    pub mode: Mode,
}

impl Standing {
    pub fn verdict(self) -> Verdict {
        match self {
            Standing { own: true, .. } | Standing { allowed: true, .. } => Verdict::Goes,
            // The mode answers no question, and gives no yes either.
            Standing { person, mode, .. } if person && mode != Mode::DontAsk => Verdict::Asks,
            _ => Verdict::Stays,
        }
    }
}

/// The question a person is asked: the first sub-agent that waits for the answer, on the Model it
/// is to run on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub id: u64,
    pub to: Arc<Destination>,
    pub agent: Leaving,
}

/// The sub-agent a question names: its type, what its call says it does, the Workflow call that
/// launched the run it belongs to, if one did, and whether it goes on with a conversation it had
/// there before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leaving {
    pub kind: String,
    pub description: String,
    pub run: Option<String>,
    pub resumed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [Mode; 5] = [
        Mode::Default,
        Mode::AcceptEdits,
        Mode::Plan,
        Mode::DontAsk,
        Mode::BypassPermissions,
    ];

    /// No mode stands for a person's yes, bypassing permissions included, and none asks where
    /// nobody can answer.
    #[test]
    fn only_a_persons_yes_lets_a_sub_agent_go_to_another_provider() {
        for mode in MODES {
            let standing = Standing {
                own: false,
                allowed: false,
                person: true,
                mode,
            };
            let asks = match mode {
                Mode::DontAsk => Verdict::Stays,
                _ => Verdict::Asks,
            };
            assert_eq!(standing.verdict(), asks, "{mode:?}");
            let nobody = Standing {
                person: false,
                ..standing
            };
            assert_eq!(nobody.verdict(), Verdict::Stays, "{mode:?}");
            for (own, allowed) in [(true, false), (false, true)] {
                let known = Standing {
                    own,
                    allowed,
                    ..nobody
                };
                assert_eq!(known.verdict(), Verdict::Goes, "{mode:?}");
            }
        }
    }
}
