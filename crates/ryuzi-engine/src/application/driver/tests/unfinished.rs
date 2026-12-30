//! What the driver tells and keeps of a Turn that goes on from a reply that stopped before it was
//! finished. The requests of such a Turn are compared with fixtures/print/unfinished-reply.json in
//! apps/cli/tests/print/unfinished_reply.rs.

use super::*;
use crate::application::chat::{Catalog, Request};

/// A Provider whose main Model's n-th reply stops as `ends[n]` says, and as `inner` ends it past
/// them.
struct Steered {
    inner: Arc<Recording>,
    ends: Mutex<VecDeque<Option<Unfinished>>>,
}

impl Provider for Steered {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(&self, credential: &Credential) -> Result<Catalog, String> {
        self.inner.connect(credential)
    }

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let mut reply = self
            .inner
            .stream(request, credential, delta, event, interrupt)?;
        if request.model == "main-model" {
            match self.ends.lock().unwrap().pop_front().flatten() {
                Some(Unfinished::Refused) => {
                    reply.refused = true;
                    reply.stop_reason = Some("refusal".into());
                }
                Some(Unfinished::NoCall) => reply.stop_reason = Some("tool_use".into()),
                None => {}
            }
        }
        Ok(reply)
    }
}

/// Runs one print Turn whose replies are `turns`, stopped as `ends` says.
fn steered(
    inner: &Arc<Recording>,
    ends: &[Option<Unfinished>],
    options: Options,
) -> (Vec<String>, tools::Turn, Spent) {
    let provider = Steered {
        inner: inner.clone(),
        ends: Mutex::new(ends.iter().copied().collect()),
    };
    let mut chat = signed_in_to(Arc::new(provider));
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let actions = print_actions(&Ran::default());
    let (seen, result, spent, _) = limited(&mut handle, &mut chat, "report", actions, options);
    (seen, result.unwrap().expect("a Turn with Actions"), spent)
}

/// A chat whose main Model gives the replies `turns`, stopped as `ends` says, and whose helper
/// Model takes its replies from them too.
fn summarizing(
    turns: Vec<Vec<Content>>,
    ends: &[Option<Unfinished>],
) -> (Arc<Recording>, Chat, Options) {
    let inner = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model", "helper-model"],
        Some("main-model"),
    );
    let inner = inner.turns(turns).shared();
    let provider = Steered {
        inner: inner.clone(),
        ends: Mutex::new(ends.iter().copied().collect()),
    };
    let store = Memory::default().with("anthropic", Credential::api_key("synthetic"));
    let mut chat = Chat::new(
        vec![Arc::new(provider) as Arc<dyn Provider>],
        Box::new(store),
    )
    .with_anthropic_fetch_model(Some("helper-model".into()));
    chat.login("anthropic").unwrap();
    let options = Options {
        tool_use_summaries: true,
        ..Options::default()
    };
    (inner, chat, options)
}

/// How many summaries `seen` tells of.
fn summaries(seen: &[String]) -> usize {
    let told = |event: &&String| event.starts_with("ToolUseSummary");
    seen.iter().filter(told).count()
}

/// The batch before a reply that is gone on from is still the last one, and is not summarized
/// again with the next request. The batch after it is, also when its call has the same ID.
#[test]
fn a_batch_is_summarized_once() {
    let says = |words| vec![text(words)];
    let turns = vec![
        vec![glob()],
        says("Listed files"),
        says("Now the report."),
        says("Again."),
        vec![glob()],
        says("Listed files again"),
        says("Done."),
    ];
    let ends = [None, Some(Unfinished::NoCall), Some(Unfinished::NoCall)];
    let (inner, mut chat, options) = summarizing(turns, &ends);
    let mut handle = Handle::new(environment());
    let actions = print_actions(&Ran::default());
    let (seen, result, _, _) = limited(&mut handle, &mut chat, "report", actions, options);
    assert_eq!(result.unwrap().unwrap().reply.text, "Done.");
    assert_eq!(summaries(&seen), 2, "{seen:?}");
    assert_eq!(inner.requests().len(), 7);
}

/// A Stop hook that blocks once.
#[derive(Default)]
struct BlocksOnce {
    blocked: bool,
}

impl PromptHooks for BlocksOnce {
    fn run(
        &mut self,
        input: &Input<'_>,
        _: &Interrupt,
        _: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        let mut responses = Responses::default();
        if matches!(input.hook, Hook::Stop { .. }) && !std::mem::replace(&mut self.blocked, true) {
            responses.blocks.push("Look again.".into());
        }
        Ok(responses)
    }
}

/// So is the batch after a Stop hook's block, whose call has the ID and the place of the one
/// before the block.
#[test]
fn a_batch_after_a_stop_hooks_block_is_summarized() {
    let says = |words| vec![text(words)];
    let turns = vec![
        vec![glob()],
        says("Listed files"),
        says("One."),
        vec![glob()],
        says("Listed files again"),
        says("Two."),
    ];
    let (inner, mut chat, options) = summarizing(turns, &[]);
    let hooks = SessionHooks::new(
        BlocksOnce::default(),
        PathBuf::from(r"D:\p\profile"),
        PathBuf::from(r"D:\p\ws"),
        "session-one",
    )
    .turn(PathBuf::from("t.jsonl"), "prompt-1".into(), None);
    let actions = print_actions(&Ran::default());
    let mut turn = turn(
        &mut chat,
        "report",
        Some((actions, Some(hooks))),
        &Kept::default(),
    );
    turn.input.options = options;
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    assert_eq!(result.unwrap().unwrap().reply.text, "Two.");
    assert_eq!(summaries(&seen), 2, "{seen:?}");
    assert_eq!(inner.requests().len(), 6);
}

/// A budget that a refused reply reaches keeps the reply as the next request would have: without
/// its thinking.
#[test]
fn a_refused_reply_at_the_budget_is_kept_without_its_thinking() {
    let thinking = Content::Thinking {
        thinking: "Withheld.".into(),
        signature: "sig".into(),
        origin: None,
        took: None,
    };
    let inner = priced_provider(vec![vec![thinking, text("Half")]]);
    let ends = [Some(Unfinished::Refused)];
    let (_, turn, spent) = steered(&inner, &ends, budget("0.0001"));
    assert!(matches!(spent.ending, Ending::Budget(_)));
    assert_eq!(turn.reply.content, [text("Half")]);
    assert!(!format!("{:?}", turn.messages).contains("Withheld."));
}

/// The client hears of each whole call of a refused reply that it did not run, before it hears
/// that the Turn goes on, also when the Turn cannot.
#[test]
fn a_refused_replys_calls_are_answered() {
    let refused = Some(Unfinished::Refused);
    let inner = priced_provider(vec![vec![glob()], vec![glob()]]);
    let (seen, turn, _) = steered(&inner, &[refused, refused], Options::default());
    assert_eq!(turn.unfinished, refused);
    let told: Vec<_> = seen
        .iter()
        .filter(|event| event.starts_with("Answered") || event.starts_with("GoingOn"))
        .map(|event| event.split('(').next().unwrap())
        .collect();
    assert_eq!(told, ["Answered", "GoingOn", "Answered"], "{seen:?}");
}
