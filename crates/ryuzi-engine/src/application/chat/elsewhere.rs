//! The Providers besides the conversation's that a person let this Session's sub-agents run on
//! (ADR 0100). A sub-agent that is to go to another one waits here for the answer, on the thread
//! its call runs on, and its client draws the question and answers it. The answers live in memory
//! alone. A yes ends with the Session, and with a logout or another account of its Provider; what
//! still runs on it then sends nothing more. A no holds for the workflow run whose agents it
//! refused, and for the calls outside one until the person's next prompt. Nothing is asked about a
//! Provider without access.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, MutexGuard, PoisonError, Weak};

use super::*;
use crate::application::tools::agent::Models;
use crate::domain::permission::Mode;
use crate::domain::release::{Destination, Leaving, Picked, Release, Standing, Verdict};

/// How often a sub-agent that waits for the answer looks whether it was stopped.
const STEP: Duration = Duration::from_millis(50);

/// A Provider and the credential a sub-agent's requests go there with, until the yes that opened
/// it ends.
#[derive(Clone)]
pub struct Route {
    pub(super) provider: Arc<dyn Provider>,
    pub(super) credential: Credential,
    ended: Arc<AtomicBool>,
}

impl Route {
    pub(super) fn new(provider: Arc<dyn Provider>, credential: Credential) -> Route {
        Route {
            provider,
            credential,
            ended: Arc::default(),
        }
    }

    /// Refuses a request once the yes ended: it is asked before each one (ADR 0075).
    pub(super) fn open(&self) -> Result<(), TurnError> {
        match self.ended.load(Ordering::SeqCst) {
            false => Ok(()),
            true => Err(TurnError::Failed(format!(
                "The user's consent to send sub-agents to {} has ended, by a logout, another \
                 account or a new Session. This request was not sent.",
                self.provider.name()
            ))),
        }
    }

    /// `interrupt` for a request on this route: no attempt at it goes once the yes ended, neither
    /// one after a wait, which ends then, nor a follow-up or one without a refused picture.
    pub(super) fn guards(&self, interrupt: &Interrupt) -> Interrupt {
        let route = self.clone();
        interrupt.while_open(move || route.open())
    }

    fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
    }
}

/// Why a sub-agent does not go: refused, with what its call is told, or stopped as it waited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denial {
    Refused(String),
    Stopped,
}

/// Says why a sub-agent's Model is refused, in the client's words.
pub type Wording = fn(&Refused) -> String;

/// The chat's Providers as a selection is resolved against them, for a caller on another thread:
/// each one's ID, name and listed Model IDs, and whether the user has access to it.
#[derive(Clone)]
pub(super) struct Offers {
    active: Option<String>,
    providers: Arc<Vec<Offering>>,
}

struct Offering {
    id: String,
    name: String,
    models: Option<Vec<String>>,
    connected: bool,
}

impl Offers {
    pub(super) fn of(chat: &Chat) -> Offers {
        let providers = (chat.offers().iter())
            .map(|offer| Offering {
                id: offer.provider.to_owned(),
                name: chat.name(offer.provider).unwrap_or_default().to_owned(),
                models: offer.models.map(<[String]>::to_vec),
                connected: offer.connected,
            })
            .collect();
        Offers {
            active: chat.session.active().map(|model| model.provider.clone()),
            providers: Arc::new(providers),
        }
    }

    /// [`Chat::resolve`] as the chat stood then.
    pub(super) fn resolve(&self, selected: &str) -> Result<ModelRef, Unresolved> {
        let offers: Vec<Offer> = (self.providers.iter())
            .map(|offering| Offer {
                provider: &offering.id,
                models: offering.models.as_deref(),
                connected: offering.connected,
            })
            .collect();
        SelectedModel::parse(selected).resolve(self.active.as_deref(), &offers)
    }

    /// The Model `selected` names for a sub-agent of a conversation on `main`
    /// ([`Chat::subagent_resolver`]).
    pub(super) fn for_sub_agent(
        &self,
        main: &ModelRef,
        selected: &str,
    ) -> Result<ModelRef, Unresolved> {
        let listed = self.providers.iter().find(|p| p.id == main.provider);
        let member =
            listed.and_then(|offering| main.family_member(selected, offering.models.as_deref()));
        match member {
            Some(member) => Ok(member),
            None if model::is_family(selected) => Ok(main.clone()),
            None => self.resolve(selected),
        }
    }

    fn name(&self, provider: &str) -> String {
        let named = self.providers.iter().find(|p| p.id == provider);
        named.map(|p| p.name.clone()).unwrap_or_default()
    }

    fn destination(&self, model: ModelRef, wording: Wording) -> Arc<Destination> {
        let name = self.name(&model.provider);
        let refused = Refused::Consent {
            model: model.clone(),
            name: name.clone(),
        };
        let unconnected = Refused::Unresolved(Unresolved::NotConnected(Unconnected {
            id: model.id.clone(),
            providers: vec![model.provider.clone()],
        }));
        Arc::new(Destination {
            unanswered: wording(&refused),
            unconnected: wording(&unconnected),
            model,
            name,
        })
    }

    /// What resolves the Models of the sub-agents of a conversation on `main`: a Model of another
    /// Provider comes with where it is.
    fn models(self, main: ModelRef, wording: Wording) -> Models {
        Arc::new(move |selected| match self.for_sub_agent(&main, selected) {
            Ok(model) if model.provider == main.provider => Ok(Picked::from(model.id)),
            Ok(model) => Ok(Picked {
                id: model.id.clone(),
                to: Some(self.destination(model, wording)),
            }),
            Err(why) => Err(wording(&Refused::Unresolved(why))),
        })
    }
}

/// The Session's answers about the Providers its sub-agents may go to, and the questions that wait
/// for one. The chat, the shell and every sub-agent share it.
#[derive(Clone, Default)]
pub struct Elsewhere(Arc<Shared>);

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    answered: Condvar,
}

#[derive(Default)]
struct State {
    /// What the last Turn's sub-agents are readied with.
    turn: Option<Readied>,
    /// The Providers a person allowed.
    allowed: Vec<Route>,
    /// A person's noes that still hold.
    noes: Vec<No>,
    /// The Providers the user has no access to any longer, until a login.
    lost: BTreeSet<String>,
    /// The questions, each kept by the sub-agents that wait for its answer.
    questions: Vec<Weak<Question>>,
    asked: u64,
}

/// A person's no for a Provider: for the agents of the workflow run that the call `run` launched,
/// or for the calls outside one.
#[derive(PartialEq, Eq)]
struct No {
    provider: String,
    run: Option<String>,
}

#[derive(Clone)]
struct Readied {
    /// The conversation's own Provider.
    own: Route,
    /// The same and a Combo's other targets ([`Chat::own_providers`]).
    providers: Arc<[String]>,
    offers: Offers,
    wording: Wording,
    /// Whether a person sits at the client.
    person: bool,
}

struct Question {
    release: Release,
    /// The run of each sub-agent that waits for the answer, none for one outside a workflow.
    waiting: Mutex<Vec<Option<String>>>,
    answer: OnceLock<Answer>,
}

/// What a question came to: the route a yes opened, a no, or that there is no access to the
/// Provider, which no yes gives.
#[derive(Clone)]
enum Answer {
    Yes(Route),
    No,
    Lost,
}

impl Question {
    fn is_for(&self, provider: &str) -> bool {
        self.answer.get().is_none() && self.release.to.model.provider == provider
    }

    fn waiting(&self) -> MutexGuard<'_, Vec<Option<String>>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A sub-agent of `run` waits no more.
    fn leave(&self, run: Option<&String>) {
        let mut waiting = self.waiting();
        if let Some(at) = waiting.iter().position(|waits| waits.as_ref() == run) {
            waiting.remove(at);
        }
    }
}

impl State {
    fn open(&mut self) -> impl Iterator<Item = Arc<Question>> + '_ {
        self.questions.retain(|question| {
            let waiting = question.upgrade();
            waiting.is_some_and(|question| question.answer.get().is_none())
        });
        self.questions.iter().filter_map(Weak::upgrade)
    }
}

impl Elsewhere {
    fn state(&self) -> MutexGuard<'_, State> {
        (self.0.state.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    fn ready(&self, turn: Readied) {
        self.state().turn = Some(turn);
    }

    /// What resolves the Models of the sub-agents that a sub-agent on `main` starts: its Model
    /// families are its own Provider's.
    pub(in crate::application) fn models_on(&self, main: &ModelRef) -> Option<Models> {
        let turn = self.state().turn.clone()?;
        let offers = Offers {
            active: Some(main.provider.clone()),
            ..turn.offers
        };
        Some(offers.models(main.clone(), turn.wording))
    }

    /// Where the sub-agent `agent`, which ended, has to be let go again before a message resumes
    /// it: its conversation goes back to the Provider it ran on and to no other. None on the
    /// conversation's own Provider, a Combo's targets among them, and in the Combo it started in,
    /// whose targets the user chose for all of the conversation.
    pub(in crate::application) fn returning(&self, agent: &AgentTurn) -> Option<Arc<Destination>> {
        let turn = self.state().turn.clone()?;
        let ran = agent.ran()?.model;
        let along = turn.own.credential.combo && agent.had(&turn.providers);
        let own = along || turn.providers.contains(&ran.provider);
        let apart = agent.route.get().is_some();
        (apart || !own).then(|| turn.offers.destination(ran, turn.wording))
    }

    /// The route to `to` for the sub-agent `agent` in `mode`, once a person allowed that Provider:
    /// asks when nobody did yet and waits for the answer until `stopped`. Sub-agents that wait
    /// for the same Provider share one question. One under a no that still holds is refused at
    /// once, and so is one to a Provider without access, with how to log in.
    pub(in crate::application) fn reach(
        &self,
        to: &Arc<Destination>,
        agent: Leaving,
        mode: Mode,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Route, Denial> {
        let provider = to.model.provider.as_str();
        let mut state = self.state();
        if state.lost.contains(provider) {
            return Err(Denial::Refused(to.unconnected.clone()));
        }
        let turn = state.turn.as_ref();
        let own = turn.filter(|turn| turn.own.provider.id() == provider);
        let allowed = (state.allowed.iter()).find(|route| route.provider.id() == provider);
        let known = own.map(|turn| &turn.own).or(allowed).cloned();
        let standing = Standing {
            own: own.is_some(),
            allowed: allowed.is_some(),
            person: turn.is_some_and(|turn| turn.person),
            mode,
        };
        match (standing.verdict(), known) {
            (Verdict::Goes, Some(route)) => return Ok(route),
            (Verdict::Asks, _) => {}
            _ => return Err(Denial::Refused(to.unanswered.clone())),
        }
        let run = agent.run.clone();
        let mut noes = state.noes.iter();
        if noes.any(|no| no.provider == provider && no.run == run) {
            return Err(Denial::Refused(declined(to)));
        }
        let open = state.open().find(|question| question.is_for(provider));
        let question = open.unwrap_or_else(|| {
            state.asked += 1;
            let question = Arc::new(Question {
                release: Release {
                    id: state.asked,
                    to: to.clone(),
                    agent,
                },
                waiting: Mutex::default(),
                answer: OnceLock::new(),
            });
            state.questions.push(Arc::downgrade(&question));
            question
        });
        question.waiting().push(run.clone());
        loop {
            match question.answer.get() {
                None => {}
                Some(Answer::Yes(route)) => return Ok(route.clone()),
                Some(Answer::No) => return Err(Denial::Refused(declined(to))),
                Some(Answer::Lost) => return Err(Denial::Refused(to.unconnected.clone())),
            }
            if stopped() {
                question.leave(run.as_ref());
                return Err(Denial::Stopped);
            }
            let waited = self.0.answered.wait_timeout(state, STEP);
            state = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// The question to ask now, if a sub-agent waits for an answer.
    pub fn question(&self) -> Option<Release> {
        let question = self.state().open().next();
        question.map(|question| question.release.clone())
    }

    /// The workflow runs, by the calls that launched them, whose agents wait for the answer to the
    /// question `id`.
    pub fn waiting_runs(&self, id: u64) -> Vec<String> {
        let asked = (self.state().open()).find(|question| question.release.id == id);
        let Some(asked) = asked else {
            return Vec::new();
        };
        let mut runs: Vec<String> = asked.waiting().iter().flatten().cloned().collect();
        runs.sort();
        runs.dedup();
        runs
    }

    /// The person sent a prompt: what they refused outside the workflows is asked about again.
    pub fn prompted(&self) {
        self.state().noes.retain(|no| no.run.is_some());
    }

    /// Drops the noes to the workflow runs that have ended: keeps one while `goes_on` holds for the
    /// call that launched its run.
    pub fn keep_runs(&self, goes_on: impl Fn(&str) -> bool) {
        let mut state = self.state();
        (state.noes).retain(|no| no.run.as_deref().is_none_or(&goes_on));
    }

    /// Answers the question `id`: with a yes, whose route holds for its Provider until the
    /// Session ends, or a no, which holds for the runs that wait and, until the person's next
    /// prompt, for the calls outside one. A Provider found without access is asked about no more
    /// until a login.
    fn answer(&self, id: u64, answer: Answer) {
        let mut state = self.state();
        let Some(asked) = state.open().find(|question| question.release.id == id) else {
            return;
        };
        let _ = asked.answer.set(answer.clone());
        let provider = &asked.release.to.model.provider;
        match answer {
            Answer::Yes(route) => state.allowed.push(route),
            Answer::No => {
                for run in asked.waiting().drain(..) {
                    let provider = provider.clone();
                    let no = No { provider, run };
                    if !state.noes.contains(&no) {
                        state.noes.push(no);
                    }
                }
            }
            Answer::Lost => {
                state.lost.insert(provider.clone());
            }
        }
        self.0.answered.notify_all();
    }

    /// The user has access to `provider`, maybe again.
    pub(super) fn connected(&self, provider: &str) {
        self.state().lost.remove(provider);
    }

    /// Ends the yes for `provider`, to which the user has no access any longer.
    pub(super) fn lose(&self, provider: &str) {
        self.state().lost.insert(provider.to_owned());
        self.close(Some(provider), &Answer::Lost);
    }

    /// Ends the yes for `provider`, or for every one without: a question about it is closed as a
    /// no.
    pub(super) fn end(&self, provider: Option<&str>) {
        self.close(provider, &Answer::No);
    }

    fn close(&self, provider: Option<&str>, answer: &Answer) {
        let mut state = self.state();
        let of = |id: &str| provider.is_none_or(|provider| provider == id);
        state.allowed.retain(|route| {
            let ends = of(route.provider.id());
            if ends {
                route.end();
            }
            !ends
        });
        // A workflow goes on in the next Session, whose person is asked again.
        (state.turn).take_if(|turn| provider == Some(turn.own.provider.id()));
        for question in state.open() {
            if of(&question.release.to.model.provider) {
                let _ = question.answer.set(answer.clone());
            }
        }
        self.0.answered.notify_all();
    }
}

/// What a call is told after a person's no.
fn declined(to: &Destination) -> String {
    format!(
        "The user chose not to send a sub-agent to {} ({}). Nothing was sent. Run the task on a \
         Model of this conversation's Provider or do it yourself, and name {} again only when the \
         user asks for it.",
        to.name,
        to.model.qualified(),
        to.name
    )
}

impl Outgoing {
    /// What the observers of a sub-agent go out on while `now` answers the conversation, which was
    /// on this as that one started: `now` on a Provider the conversation had then, a Combo's target
    /// too, else this. They tell what the sub-agent did, which goes to no Provider the conversation
    /// goes to later, as the sub-agent's own conversation does not ([`Elsewhere::returning`]).
    pub(in crate::application) fn watching(self: &Arc<Self>, now: Arc<Outgoing>) -> Arc<Outgoing> {
        match self.own.iter().any(|own| own == now.answering()) {
            true => now,
            false => self.clone(),
        }
    }

    /// Whether the conversation begins again with this Turn, on a Provider that it did not have in
    /// its last one: nobody was asked about what was said there. `had` holds the Providers of the
    /// last Turn, and from now on those of this one.
    pub(in crate::application) fn begins_elsewhere(&self, had: &mut Option<Arc<[String]>>) -> bool {
        let had = had.replace(self.own.clone());
        self.begins && had.is_some_and(|had| self.own.iter().any(|own| !had.contains(own)))
    }
}

impl Chat {
    /// The answers about the Providers this Session's sub-agents may go to.
    pub fn elsewhere(&self) -> &Elsewhere {
        &self.elsewhere
    }

    /// Readies the sub-agents of a Turn on `outgoing`, refused in the words of `wording`: what
    /// resolves the Models chosen for them. One of another Provider waits for the answer of the
    /// `person` at the client; without one it is refused.
    pub fn agent_models(&self, outgoing: &Outgoing, wording: Wording, person: bool) -> Models {
        let (provider, credential, _) = outgoing.destination();
        let offers = Offers::of(self);
        self.elsewhere.ready(Readied {
            own: Route::new(provider, credential),
            providers: outgoing.own.clone(),
            offers: offers.clone(),
            wording,
            person,
        });
        offers.models(outgoing.model(), wording)
    }

    /// The person's answer to the question `id`: a yes lets this Session's sub-agents go to its
    /// Provider, on the account in use there now, until the Session ends. Without access to it
    /// any longer nothing is allowed, and that is told, not a no. The conversation itself is not
    /// let go there (ADR 0010).
    pub fn answer_elsewhere(&self, release: &Release, yes: bool) {
        let route = yes.then(|| self.route(&release.to.model.provider));
        let answer = match route {
            Some(Ok((provider, credential))) => Answer::Yes(Route::new(provider, credential)),
            Some(Err(_)) => Answer::Lost,
            None => Answer::No,
        };
        self.elsewhere.answer(release.id, answer);
    }
}

#[cfg(test)]
mod tests;
