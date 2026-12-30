//! What a client of the engine declares it can answer (ADR 0063): the engine asks a client only
//! for the answers it declared, and takes the recorded non-interactive outcome for any other.

/// The answers a client can give while a Turn runs. Print mode declares none of them and the
/// shell all four. A sign-in step is declared and carried, and no Turn asks for one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClientCapabilities {
    /// Answers a permission question: a verdict that asks becomes a question, also a sub-agent's.
    pub permission_question: bool,
    /// Answers the questions AskUserQuestion puts to the user.
    pub user_question: bool,
    /// Approves a plan: EnterPlanMode and ExitPlanMode are offered.
    pub plan_approval: bool,
    /// Takes a sign-in step.
    pub sign_in: bool,
}

impl ClientCapabilities {
    /// A client that can answer nothing, as print mode.
    pub fn none() -> ClientCapabilities {
        ClientCapabilities::default()
    }

    /// A client that can answer everything, as the shell.
    pub fn all() -> ClientCapabilities {
        ClientCapabilities {
            permission_question: true,
            user_question: true,
            plan_approval: true,
            sign_in: true,
        }
    }
}
