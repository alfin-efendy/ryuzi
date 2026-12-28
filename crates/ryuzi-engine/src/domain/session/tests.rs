//! The routing table of the original product design "Routing, access and consent", row by row.

use super::*;

fn model(provider: &str, id: &str) -> ModelRef {
    ModelRef {
        provider: provider.to_owned(),
        id: id.to_owned(),
    }
}

/// A Session with one exchange answered by `active`.
fn with_history(active: &ModelRef) -> Session {
    let mut session = Session::default();
    assert_eq!(
        session.choose(active.clone()),
        Choice::Selected(active.clone())
    );
    session.submit("First prompt.", &active.provider).unwrap();
    session.complete("First reply.");
    session
}

#[test]
fn an_empty_session_takes_a_default_model_and_otherwise_stays_unset() {
    let mut session = Session::default();
    assert_eq!(session.login("openai", None, None), Login::AccessOnly);
    assert_eq!(session.active(), None);
    let adopted = model("anthropic", "anthropic-default");
    assert_eq!(
        session.login("anthropic", None, Some("anthropic-default")),
        Login::Adopted(adopted.clone())
    );
    assert_eq!(session.active(), Some(&adopted));
    // A usable Active Model stays when another Provider with a default logs in.
    assert_eq!(
        session.login("openai", None, Some("openai-default")),
        Login::Kept
    );
    assert_eq!(session.active(), Some(&adopted));
}

#[test]
fn an_empty_session_switches_provider_without_consent() {
    let mut session = Session::default();
    session.login("anthropic", None, Some("anthropic-default"));
    let target = model("openai", "openai-default");
    assert_eq!(
        session.choose(target.clone()),
        Choice::Selected(target.clone())
    );
    assert_eq!(session.active(), Some(&target));
    assert_eq!(session.pending(), None);
}

/// The Model the person said yes to replaces the launch's configured one: a later login to that
/// one's Provider does not make it the Session's again.
#[test]
fn a_consent_ends_the_configured_model() {
    let mut session = Session::default();
    session.configure(unconnected("openai-default", &["openai"]), true);
    session.restore(vec![Message::User("First prompt.".into())]);
    let chosen = model("anthropic", "anthropic-default");
    let asked = session.choose(chosen.clone());
    assert!(matches!(asked, Choice::Confirm(_)), "{asked:?}");
    assert_eq!(session.confirm(), Some(chosen.clone()));
    assert_eq!(session.login("openai", None, None), Login::Kept);
    assert_eq!(session.active(), Some(&chosen));
}

/// What earlier work still reports counts as content of an empty Session: another Provider, and
/// none active yet, gets it by consent alone. Another Model of the same Provider needs none.
#[test]
fn an_empty_session_whose_agents_report_waits_for_consent() {
    let mut session = Session::default();
    let first = model("anthropic", "first");
    let consent = |target: &ModelRef| {
        Choice::Confirm(Consent {
            target: target.clone(),
            messages: 0,
            reports: true,
        })
    };
    let chosen = session.choose_recipient(first.clone(), false, true);
    assert_eq!(chosen, consent(&first));
    assert_eq!(session.active(), None);
    assert_eq!(session.confirm(), Some(first));
    let same = model("anthropic", "second");
    let chosen = session.choose_recipient(same.clone(), false, true);
    assert_eq!(chosen, Choice::Selected(same.clone()));
    let other = model("openai", "openai-default");
    let chosen = session.choose_recipient(other.clone(), false, true);
    assert_eq!(chosen, consent(&other));
    session.cancel();
    assert_eq!(session.active(), Some(&same));
    let chosen = session.choose_recipient(other.clone(), false, false);
    assert_eq!(chosen, Choice::Selected(other));
}

#[test]
fn a_same_provider_change_needs_no_consent_even_with_history() {
    let first = model("anthropic", "anthropic-default");
    let mut session = with_history(&first);
    let other = model("anthropic", "anthropic-other");
    assert_eq!(
        session.choose(other.clone()),
        Choice::Selected(other.clone())
    );
    assert_eq!(session.active(), Some(&other));
}

#[test]
fn another_provider_with_history_waits_for_consent_and_cancel_keeps_the_selection() {
    let first = model("anthropic", "anthropic-default");
    let mut session = with_history(&first);
    let target = model("openai", "openai-default");
    assert_eq!(
        session.choose(target.clone()),
        Choice::Confirm(Consent {
            target: target.clone(),
            messages: 2,
            reports: false,
        })
    );
    // Pending: the previous selection stays and still receives requests.
    assert_eq!(session.active(), Some(&first));
    assert_eq!(session.pending(), Some(&target));
    assert!(session.submit("Second prompt.", "openai").is_err());
    assert_eq!(
        session.submit("Second prompt.", "anthropic"),
        Ok(first.clone())
    );
    session.complete("Second reply.");
    assert_eq!(session.cancel(), Some(target));
    assert_eq!(session.active(), Some(&first));
    assert_eq!(session.pending(), None);
}

#[test]
fn accepting_sets_the_model_and_only_a_submitted_prompt_releases_the_wait() {
    let first = model("anthropic", "anthropic-default");
    let mut session = with_history(&first);
    let target = model("openai", "openai-default");
    session.choose(target.clone());
    assert_eq!(session.confirm(), Some(target.clone()));
    assert_eq!(session.active(), Some(&target));
    // Only a submitted prompt releases the wait, not a helper's request, whatever it is for.
    assert_eq!(session.dispatch("openai"), Err(Denied::AwaitingPrompt));
    // A same-Provider change cannot release the wait.
    let sibling = model("openai", "openai-other");
    assert_eq!(
        session.choose(sibling.clone()),
        Choice::Selected(sibling.clone())
    );
    assert_eq!(session.dispatch("openai"), Err(Denied::AwaitingPrompt));
    // The old Provider receives nothing more.
    assert_eq!(
        session.submit("Second prompt.", "anthropic"),
        Err(Denied::OtherProvider {
            recipient: "anthropic".into(),
            active: "openai".into(),
        })
    );
    assert_eq!(
        session.submit("Second prompt.", "openai"),
        Ok(sibling.clone())
    );
    assert_eq!(session.dispatch("openai"), Ok(sibling));
    // Even after the prompt, a helper aimed at the other Provider is denied.
    assert_eq!(
        session.dispatch("anthropic"),
        Err(Denied::OtherProvider {
            recipient: "anthropic".into(),
            active: "openai".into(),
        })
    );
}

#[test]
fn helpers_before_the_first_prompt_are_denied() {
    let mut session = Session::default();
    session.login("anthropic", None, Some("anthropic-default"));
    assert_eq!(session.dispatch("anthropic"), Err(Denied::AwaitingPrompt));
}

#[test]
fn lost_access_unsets_the_model_keeps_history_and_a_later_login_adds_access_only() {
    let first = model("anthropic", "anthropic-default");
    let mut session = with_history(&first);
    session.choose(model("openai", "openai-default"));
    session.lose("anthropic");
    assert_eq!(session.active(), None);
    assert_eq!(
        session.pending(),
        None,
        "the pending selection is discarded"
    );
    assert_eq!(session.history().len(), 2);
    assert_eq!(
        session.submit("Second prompt.", "anthropic"),
        Err(Denied::NoModel)
    );
    // A Default Model cannot acquire the history.
    assert_eq!(
        session.login("openai", None, Some("openai-default")),
        Login::AccessOnly
    );
    assert_eq!(session.active(), None);
    assert_eq!(
        session.submit("Second prompt.", "openai"),
        Err(Denied::NoModel)
    );
    // A selection from none waits for consent; cancelling leaves the Model unset.
    let target = model("openai", "openai-default");
    assert_eq!(
        session.choose(target.clone()),
        Choice::Confirm(Consent {
            target,
            messages: 2,
            reports: false,
        })
    );
    assert!(session.cancel().is_some());
    assert_eq!(session.active(), None);
}

#[test]
fn an_unavailable_model_is_unset() {
    let first = model("anthropic", "anthropic-default");
    let mut session = with_history(&first);
    session.remove_model(&model("anthropic", "anthropic-other"));
    assert_eq!(session.active(), Some(&first));
    session.remove_model(&first);
    assert_eq!(session.active(), None);
    assert_eq!(session.history().len(), 2);
}

/// An empty Session whose first prompt, to `active`, is still being answered.
fn answering_first(active: &ModelRef) -> Session {
    let mut session = Session::default();
    session.choose(active.clone());
    session.submit("First prompt.", &active.provider).unwrap();
    session
}

#[test]
fn a_running_first_turn_is_content_so_another_provider_waits_for_its_end() {
    let first = model("anthropic", "anthropic-default");
    let mut session = answering_first(&first);
    let target = model("openai", "openai-default");
    assert_eq!(session.choose(target.clone()), Choice::Wait(target.clone()));
    assert_eq!(session.active(), Some(&first));
    assert_eq!(session.pending(), None);
    assert_eq!(session.confirm(), None);
    assert_eq!(session.active(), Some(&first));
    // A same-Provider change applies at once: the running Turn keeps its destination.
    let sibling = model("anthropic", "anthropic-other");
    assert_eq!(
        session.choose(sibling.clone()),
        Choice::Selected(sibling.clone())
    );
    // Once the reply completes, the switch asks for consent to the whole exchange.
    session.complete("First reply.");
    assert_eq!(
        session.choose(target.clone()),
        Choice::Confirm(Consent {
            target,
            messages: 2,
            reports: false,
        })
    );
}

#[test]
fn a_login_during_the_first_turn_adopts_no_default_model() {
    let first = model("anthropic", "anthropic-default");
    let mut session = answering_first(&first);
    session.lose("anthropic");
    assert_eq!(
        session.login("openai", None, Some("openai-default")),
        Login::AccessOnly
    );
    assert_eq!(session.active(), None);
    let target = model("openai", "openai-default");
    assert_eq!(session.choose(target.clone()), Choice::Wait(target));
    assert_eq!(session.active(), None);
    session.complete("First reply.");
    assert_eq!(session.history().len(), 2);
}

#[test]
fn a_prompt_waits_for_the_running_turn() {
    let first = model("anthropic", "anthropic-default");
    let mut session = answering_first(&first);
    assert_eq!(
        session.submit("Second prompt.", "anthropic"),
        Err(Denied::TurnRunning)
    );
    session.complete("First reply.");
    assert_eq!(session.submit("Second prompt.", "anthropic"), Ok(first));
    session.complete("Second reply.");
    assert_eq!(
        session.history(),
        [
            Message::User("First prompt.".into()),
            Message::Assistant("First reply.".into()),
            Message::User("Second prompt.".into()),
            Message::Assistant("Second reply.".into()),
        ]
    );
}

#[test]
fn a_consent_given_after_the_history_changed_selects_nothing() {
    let first = model("anthropic", "anthropic-default");
    let mut session = with_history(&first);
    let target = model("openai", "openai-default");
    assert!(matches!(session.choose(target.clone()), Choice::Confirm(_)));
    // A prompt to the Active Model changes what the consent was asked for.
    session.submit("Second prompt.", "anthropic").unwrap();
    session.complete("Second reply.");
    assert_eq!(session.confirm(), None);
    assert_eq!(session.active(), Some(&first));
    assert_eq!(session.pending(), None);
    // Asked again, it counts the new exchange.
    assert_eq!(
        session.choose(target.clone()),
        Choice::Confirm(Consent {
            target: target.clone(),
            messages: 4,
            reports: false,
        })
    );
    assert_eq!(session.confirm(), Some(target));
}

#[test]
fn a_failed_first_turn_leaves_the_session_empty() {
    let first = model("anthropic", "anthropic-default");
    let mut session = answering_first(&first);
    session.fail();
    assert_eq!(session.history(), []);
    let target = model("openai", "openai-default");
    assert_eq!(
        session.choose(target.clone()),
        Choice::Selected(target.clone())
    );
    assert_eq!(session.active(), Some(&target));
}

#[test]
fn history_holds_completed_exchanges_in_order() {
    let first = model("anthropic", "anthropic-default");
    let mut session = with_history(&first);
    session.submit("Second prompt.", "anthropic").unwrap();
    session.complete("Second reply.");
    assert_eq!(
        session.history(),
        [
            Message::User("First prompt.".into()),
            Message::Assistant("First reply.".into()),
            Message::User("Second prompt.".into()),
            Message::Assistant("Second reply.".into()),
        ]
    );
}

#[test]
fn a_prompts_attachments_join_the_history_before_it_or_go_with_it() {
    let first = model("anthropic", "anthropic-default");
    let attached = vec![Attachment {
        path: "D:\\w\\a.txt".into(),
        reading: crate::domain::context::Reading::Whole,
        numbered: "1\ta".into(),
    }];
    let mut session = with_history(&first);
    session
        .submit_with("Dropped.", attached.clone(), "anthropic")
        .unwrap();
    session.fail();
    assert_eq!(session.history().len(), 2);
    session
        .submit_with("Second prompt.", attached.clone(), "anthropic")
        .unwrap();
    session.complete_with(vec![Message::Assistant("Second reply.".into())]);
    assert_eq!(
        session.history()[2..],
        [
            Message::Attached(attached),
            Message::User("Second prompt.".into()),
            Message::Assistant("Second reply.".into()),
        ]
    );
}

fn unconnected(id: &str, providers: &[&str]) -> Unconnected {
    Unconnected {
        id: id.to_owned(),
        providers: providers
            .iter()
            .map(|provider| provider.to_string())
            .collect(),
    }
}

/// ADR 0036's login rule: a launch-configured Model without access stays when the Provider logged
/// in to serves it, unless its selector named another Provider; otherwise that Provider's Default Model replaces it, or, with
/// none, the selection stays and the login adds access only. Until then a prompt is refused.
#[test]
fn a_login_keeps_a_configured_model_it_serves_and_otherwise_takes_its_default() {
    let catalog = [
        "anthropic-default".to_owned(),
        "claude-haiku-4-5".to_owned(),
    ];
    let configured = || {
        let mut session = Session::default();
        session.configure(
            unconnected("claude-haiku-4-5", &["anthropic", "openai"]),
            false,
        );
        session
    };
    let mut session = configured();
    assert_eq!(session.active(), None);
    assert_eq!(session.model_id(), Some("claude-haiku-4-5"));
    assert_eq!(
        session.submit("Hello.", "anthropic"),
        Err(Denied::NotLoggedIn(unconnected(
            "claude-haiku-4-5",
            &["anthropic", "openai"]
        )))
    );
    assert_eq!(
        session.dispatch("anthropic"),
        Err(Denied::NotLoggedIn(unconnected(
            "claude-haiku-4-5",
            &["anthropic", "openai"]
        )))
    );
    assert_eq!(
        session.recipient(),
        session.dispatch("openai").map(|m| m.provider)
    );
    // The Provider lists it and its catalog serves it: the Model stays, now on that Provider.
    assert_eq!(
        session.login("anthropic", Some(&catalog), Some("anthropic-default")),
        Login::Kept
    );
    assert_eq!(
        session.active(),
        Some(&model("anthropic", "claude-haiku-4-5"))
    );
    assert_eq!(
        session.submit("Hello.", "anthropic"),
        Ok(model("anthropic", "claude-haiku-4-5"))
    );
    // A catalog that lists no IDs serves it too.
    let mut session = configured();
    assert_eq!(session.login("openai", None, None), Login::Kept);
    assert_eq!(session.active(), Some(&model("openai", "claude-haiku-4-5")));
    // A catalog without it: the Provider's Default Model, with both IDs named.
    let mut session = configured();
    let others = ["openai-default".to_owned()];
    assert_eq!(
        session.login("openai", Some(&others), Some("openai-default")),
        Login::Replaced {
            configured: "claude-haiku-4-5".into(),
            model: model("openai", "openai-default"),
        }
    );
    assert_eq!(session.active(), Some(&model("openai", "openai-default")));
    assert_eq!(session.model_id(), Some("openai-default"));
    // Without a Default Model the selection stays, still without access.
    let mut session = configured();
    assert_eq!(
        session.login("openai", Some(&others), None),
        Login::AccessOnly
    );
    assert_eq!(session.active(), None);
    assert_eq!(session.model_id(), Some("claude-haiku-4-5"));
    // A qualified configured ID stays only on the Provider it names.
    let mut session = Session::default();
    session.configure(unconnected("claude-haiku-4-5", &["anthropic"]), true);
    assert_eq!(
        session.login("openai", None, Some("openai-default")),
        Login::Replaced {
            configured: "claude-haiku-4-5".into(),
            model: model("openai", "openai-default"),
        }
    );
    // An explicit selection replaces it; a logout of the only Provider that listed it ends it.
    let mut session = configured();
    let chosen = model("openai", "openai-other");
    assert_eq!(
        session.choose(chosen.clone()),
        Choice::Selected(chosen.clone())
    );
    assert_eq!(session.model_id(), Some("openai-other"));
    session.lose("openai");
    assert_eq!(session.model_id(), None);
    let mut session = Session::default();
    session.configure(
        unconnected("claude-haiku-4-5", &["anthropic", "openai"]),
        false,
    );
    session.lose("openai");
    assert_eq!(session.model_id(), Some("claude-haiku-4-5"));
    session.lose("anthropic");
    assert_eq!(session.model_id(), None);
    assert_eq!(session.submit("Hello.", "anthropic"), Err(Denied::NoModel));
}

/// "On resume or fork, revalidate the destination": a run that cannot ask for consent reopens a
/// history its journal last sent to the Active Model's Provider, or one whose route names none,
/// and is refused one last sent to another Provider, changing nothing (ADR 0010, part 3). Without
/// an Active Model nothing is judged, and the dispatch check refuses the prompt as before.
#[test]
fn a_headless_reopen_keeps_the_provider_the_history_last_went_to() {
    let history = with_history(&model("anthropic", "anthropic-default"))
        .history()
        .to_vec();
    let launched = |active: &ModelRef| {
        let mut session = Session::default();
        session.choose(active.clone());
        session
    };
    let other = model("anthropic", "anthropic-other");
    for route in [Some("anthropic::anthropic-default"), Some("bare-id"), None] {
        let mut session = launched(&other);
        assert_eq!(session.reopen(history.clone(), route), Ok(()), "{route:?}");
        assert_eq!(session.history(), history.as_slice());
        assert_eq!(session.submit("Next.", "anthropic"), Ok(other.clone()));
    }
    let openai = model("openai", "openai-default");
    let mut session = launched(&openai);
    assert_eq!(
        session.reopen(history.clone(), Some("anthropic::anthropic-default")),
        Err(Consent {
            target: openai.clone(),
            messages: 2,
            reports: false,
        })
    );
    assert!(session.is_empty(), "the refused history was restored");
    assert_eq!(session.active(), Some(&openai));
    let mut session = launched(&openai);
    assert_eq!(session.reopen(Vec::new(), Some("anthropic::m")), Ok(()));
    let mut session = Session::default();
    session.configure(unconnected("anthropic-default", &["anthropic"]), false);
    assert_eq!(session.reopen(history.clone(), Some("openai::m")), Ok(()));
    assert_eq!(
        session.submit("Next.", "anthropic"),
        Err(Denied::NotLoggedIn(unconnected(
            "anthropic-default",
            &["anthropic"]
        )))
    );
}
