//! A sub-agent on its way to a Model of another Provider (ADR 0100): it goes once a person let
//! this Session's sub-agents go there, and its call or its workflow waits for that answer
//! ([`crate::application::chat::elsewhere`]).

use super::super::{judged, Actions, Background, Cancel, Effects, SharedJudgement};
use super::{Child, Models, Runner, Template};
use crate::application::chat::elsewhere::{Denial, Elsewhere};
use crate::application::chat::AgentTurn;
use crate::domain::model::ModelRef;
use crate::domain::permission::Mode;
use crate::domain::release::Leaving;

impl Runner {
    /// Judges the Models of the sub-agents these Actions start on `home`, what their own requests
    /// go out on when that is settled: a Model family is then one of that Provider.
    pub(super) fn judge_models_on(&mut self, home: Option<ModelRef>) {
        let models = (self.elsewhere.as_ref()).and_then(|elsewhere| elsewhere.models_on(&home?));
        if models.is_some() {
            self.models = models;
        }
    }

    /// Has the sub-agents these Actions start go the way of `child`, which runs within a call of
    /// theirs, as those of a worker's sub-agent go its way. Returns the way they went before.
    pub(super) fn go_with(&mut self, child: &AgentTurn) -> Way {
        let before = Way {
            models: self.models.clone(),
            driving: self.driving.replace(child.clone()),
        };
        self.judge_models_on(child.home());
        before
    }

    pub(super) fn go_back(&mut self, Way { models, driving }: Way) {
        self.models = models;
        self.driving = driving;
    }
}

/// Which way the sub-agents that Actions start go: what their Models are judged on, and the
/// sub-agent within a call they go with.
pub(super) struct Way {
    models: Option<Models>,
    driving: Option<AgentTurn>,
}

/// The permission mode the question is asked in: the Session's as it is now, or dontAsk where the
/// sub-agent whose call this is asks nobody by its definition (ticket 76).
fn mode<E: Effects>(actions: &Actions<E>) -> Mode {
    let silent = {
        let own = actions.judged();
        own.asks_nobody || own.shell_mode() == Mode::DontAsk
    };
    if silent {
        return Mode::DontAsk;
    }
    match &actions.agents.live {
        Some(live) => judged(live).shell_mode(),
        None => actions.judged().shell_mode(),
    }
}

/// Opens the route of `turn` to the other Provider it is to go to, if it is to go to one.
fn open(
    elsewhere: Option<&Elsewhere>,
    turn: &AgentTurn,
    agent: Leaving,
    mode: Mode,
    cancel: &Cancel,
) -> Result<(), Denial> {
    let Some(to) = turn.to() else {
        return Ok(());
    };
    let refused = || Denial::Refused(to.unanswered.clone());
    let elsewhere = elsewhere.ok_or_else(refused)?;
    turn.go(elsewhere.reach(to, agent, mode, &|| cancel.is_cancelled())?);
    Ok(())
}

/// Lets `child` go to the Provider of its Model, once a person allowed it when that is another
/// one than the conversation's. `cancel` stops the wait.
pub(super) fn released<E: Effects>(
    actions: &Actions<E>,
    child: &Child,
    cancel: &Cancel,
) -> Result<(), Denial> {
    let agent = Leaving {
        kind: child.kind.clone(),
        description: child.description.clone(),
        ..Leaving::default()
    };
    let elsewhere = actions.agents.elsewhere.as_ref();
    open(elsewhere, &child.turn, agent, mode(actions), cancel)
}

/// Lets `child`, which ended, go on where it ran when that is another Provider than the
/// conversation's: its conversation so far goes back there, once a person allowed it, and never to
/// the Provider the conversation is on by now. Otherwise why it does not go on.
pub(super) fn released_again<E: Effects>(
    actions: &Actions<E>,
    child: &mut Child,
) -> Result<(), String> {
    let elsewhere = actions.agents.elsewhere.as_ref();
    let Some((elsewhere, to)) =
        elsewhere.and_then(|elsewhere| Some((elsewhere, elsewhere.returning(&child.turn)?)))
    else {
        return Ok(());
    };
    let agent = Leaving {
        kind: child.kind.clone(),
        description: child.description.clone(),
        resumed: true,
        ..Leaving::default()
    };
    let calling = actions.agents.calling.as_ref();
    let stopped = || calling.is_some_and(Cancel::is_cancelled);
    match elsewhere.reach(&to, agent, mode(actions), &stopped) {
        Ok(route) => {
            child.turn = child.turn.again_on(route);
            Ok(())
        }
        Err(Denial::Refused(why)) if why == to.unconnected => Err(format!(
            "its conversation ran on {} and goes on nowhere else. {why}",
            to.name
        )),
        Err(Denial::Refused(_)) => Err(format!(
            "its conversation ran on {} and the user did not let it go on there. Start a new agent \
             with what it needs to know instead",
            to.name
        )),
        Err(Denial::Stopped) => Err("the call was stopped".to_owned()),
    }
}

/// What a workflow's agent waits with for a person's answer, apart from its run's template, which
/// the run's other agents start from meanwhile.
pub struct Releasing {
    elsewhere: Option<Elsewhere>,
    live: SharedJudgement,
}

impl Template {
    pub fn releasing(&self) -> Releasing {
        Releasing {
            elsewhere: self.runner.elsewhere.clone(),
            live: self.live.clone(),
        }
    }
}

impl Releasing {
    /// Lets the workflow's agent `task` go to the Provider of its Model, as [`released`] does.
    pub fn release(&self, task: &Background, cancel: &Cancel) -> Result<(), Denial> {
        let Some(launched) = &task.launched else {
            return Ok(());
        };
        let agent = Leaving {
            kind: launched.kind.clone(),
            description: task.shell.description.clone(),
            run: Some(task.call.clone()),
            resumed: false,
        };
        let mode = judged(&self.live).shell_mode();
        open(self.elsewhere.as_ref(), &launched.turn, agent, mode, cancel)
    }
}
