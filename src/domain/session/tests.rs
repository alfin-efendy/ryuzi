//! The routing table of plans/001-product-design.md "Routing, access and consent", row by row.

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
    assert_eq!(session.login("openai", None), Login::AccessOnly);
    assert_eq!(session.active(), None);
    let adopted = model("anthropic", "anthropic-default");
    assert_eq!(
        session.login("anthropic", Some("anthropic-default")),
        Login::Adopted(adopted.clone())
    );
    assert_eq!(session.active(), Some(&adopted));
    // A usable Active Model stays when another Provider with a default logs in.
    assert_eq!(session.login("openai", Some("openai-default")), Login::Kept);
    assert_eq!(session.active(), Some(&adopted));
}

#[test]
fn an_empty_session_switches_provider_without_consent() {
    let mut session = Session::default();
    session.login("anthropic", Some("anthropic-default"));
    let target = model("openai", "openai-default");
    assert_eq!(
        session.choose(target.clone()),
        Choice::Selected(target.clone())
    );
    assert_eq!(session.active(), Some(&target));
    assert_eq!(session.pending(), None);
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
    // Only a submitted prompt releases the wait, not a helper's request of any intent.
    for intent in [
        Intent::Prompt,
        Intent::Compaction,
        Intent::Suggestion,
        Intent::Fallback,
        Intent::Delegated,
        Intent::Title,
    ] {
        assert_eq!(
            session.dispatch(intent, "openai"),
            Err(Denied::AwaitingPrompt),
            "{intent:?}"
        );
    }
    // A same-Provider change cannot release the wait.
    let sibling = model("openai", "openai-other");
    assert_eq!(
        session.choose(sibling.clone()),
        Choice::Selected(sibling.clone())
    );
    assert_eq!(
        session.dispatch(Intent::Compaction, "openai"),
        Err(Denied::AwaitingPrompt)
    );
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
    assert_eq!(session.dispatch(Intent::Compaction, "openai"), Ok(sibling));
    // Even after the prompt, a helper aimed at the other Provider is denied.
    assert_eq!(
        session.dispatch(Intent::Suggestion, "anthropic"),
        Err(Denied::OtherProvider {
            recipient: "anthropic".into(),
            active: "openai".into(),
        })
    );
}

#[test]
fn helpers_before_the_first_prompt_are_denied() {
    let mut session = Session::default();
    session.login("anthropic", Some("anthropic-default"));
    for intent in [
        Intent::Compaction,
        Intent::Suggestion,
        Intent::Fallback,
        Intent::Delegated,
    ] {
        assert_eq!(
            session.dispatch(intent, "anthropic"),
            Err(Denied::AwaitingPrompt)
        );
    }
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
        session.login("openai", Some("openai-default")),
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
