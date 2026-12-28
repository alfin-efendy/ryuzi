//! A Turn of a teammate that the person interrupts in its view, what ends the wait of one that is
//! to send a request again, and what outlasts the summary of its history (F12 R62, ticket 97;
//! fixtures/background/team-interrupt-120x40.json, the cases named below), with the Model's
//! replies given directly.

use super::lifecycle::Seen;
use super::*;
use crate::application::chat::USER_INTERRUPT;
use crate::application::retry::{self, Interrupt};
use crate::application::tools::REJECTED;
use crate::domain::command::{Catalog, Command, Origin, PromptFile, SkillPrompt};
use crate::domain::turn::Answer as Refusal;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::Ordering;

/// Answers one request of the teammate, given the team and the interrupt the request goes out on.
type Answers<'a> = Box<dyn FnMut(&Team, &Interrupt) -> Result<Reply, TurnError> + 'a>;

fn answers<'a>(reply: Reply) -> Answers<'a> {
    Box::new(move |_, _| Ok(reply.clone()))
}

/// Runs the teammate the lead started last with `replies`, and stops it once it rests after the
/// last of them: the messages of each of its requests. A request past them stops it too.
fn run<'a>(
    actions: &mut Actions<&'a mut Memory>,
    own: &'a mut Memory,
    replies: Vec<Answers<'_>>,
) -> Vec<Vec<Message>> {
    let seen = Seen {
        team: actions.agents.team.clone(),
        answered: Arc::default(),
        over: Arc::default(),
    };
    let count = replies.len();
    let mut replies = VecDeque::from(replies);
    let mut requests = Vec::new();
    let (mut worker, _, cancel) = actions.next_teammate(|| own).expect("a teammate");
    thread::scope(|scope| {
        let stopping = seen.clone();
        scope.spawn(move || {
            stopping.rests_after(count);
            stopping.team.stop("alpha");
        });
        let end = worker.run_agent(
            &cancel,
            &mut |request, _, interrupt| {
                requests.push(request.messages);
                let Some(mut reply) = replies.pop_front() else {
                    seen.team.stop("alpha");
                    return Err(TurnError::Interrupted);
                };
                let reply = reply(&seen.team, interrupt);
                seen.answered.fetch_add(1, Ordering::SeqCst);
                reply
            },
            &mut |_, _| Ok(()),
            &mut |_, _| Answer::Unanswerable,
            &mut |_, _, _| None,
        );
        seen.over.store(true, Ordering::SeqCst);
        assert!(end.is_none(), "a teammate ends only when it is stopped");
    });
    requests
}

/// Escape comes while the request is out, and `then` happens after it.
fn escaped<'a>(then: impl Fn(&Team) + 'a) -> Answers<'a> {
    Box::new(move |team, interrupt| {
        assert!(team.interrupt(&id(team)), "it works");
        assert!(interrupt.is_set(), "the request ends");
        then(team);
        Err(TurnError::Interrupted)
    })
}

fn id(team: &Team) -> String {
    team.members()[0].id.clone()
}

fn line(text: &str) -> Message {
    Message::User(text.into())
}

/// A prompt that carries the lead's message `text`.
fn from_lead(text: &str) -> Message {
    line(&format!(
        "<teammate-message teammate_id=\"team-lead\">\n{text}\n</teammate-message>"
    ))
}

/// What the lead's prompt `mail` tells of a Turn that was interrupted.
fn assert_interrupted(mail: &str) {
    let notice = &notices(mail)[0];
    assert_eq!(notice["idleReason"], "interrupted", "{mail}");
    assert_eq!(notice.get("result"), None, "{mail}");
    let row = "\u{25cf} Teammate @alpha was interrupted";
    let shown = mail_rows(mail).expect("a team's mail");
    assert_eq!(shown[0], Told::Row(row.into()), "{mail}");
}

/// t-escape: Escape ends the running Turn alone. The teammate stays on the team, the lead is told
/// that it was interrupted, with no result, and the next line starts a Turn with the rounds that
/// were finished and an interrupt in the place of the request that was out.
#[test]
fn an_interrupted_turn_leaves_its_history_for_the_next_one() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let told = RefCell::new(None);
    let requests = run(
        &mut actions,
        &mut own,
        vec![
            answers(uses("toolu_r", "Read", r#"{"file_path":"none.txt"}"#)),
            escaped(|team| assert!(team.type_to(&id(team), "TYPED".into()))),
            Box::new(|team, _| {
                *told.borrow_mut() = team.take_mail();
                Ok(says("ALPHA-TWO"))
            }),
        ],
    );
    let kept = requests[1].len();
    assert_eq!(requests[2][..kept], requests[1][..]);
    assert_eq!(requests[2][kept..], [line(USER_INTERRUPT), line("TYPED")]);
    assert_interrupted(&told.take().expect("the notice"));
    let after = team.take_mail().expect("the notice of the next Turn");
    let after = &notices(&after)[0];
    assert_eq!(after["idleReason"], "available", "{after}");
    assert_eq!(after["result"], "ALPHA-TWO", "{after}");
}

/// t-escape-tool: Escape while a call runs. Its result says that the call was refused, and no
/// text of an interrupt follows it.
#[test]
fn an_interrupted_call_leaves_its_refusal_alone() {
    let (mut main, mut own) = (Memory::default(), Memory::default());
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let stopping = team.clone();
    own.during_bash = Some(Box::new(move || {
        assert!(stopping.interrupt(&id(&stopping)), "it works");
        stopping.send(Sender::Lead, "alpha", None, "GO_ON").unwrap();
    }));
    let requests = run(
        &mut actions,
        &mut own,
        vec![
            answers(uses("toolu_b", "Bash", r#"{"command":"echo NEVER"}"#)),
            answers(says("ALPHA-TWO")),
        ],
    );
    let [.., call, results, prompt] = &requests[1][..] else {
        panic!("{requests:?}");
    };
    assert!(format!("{call:?}").contains("toolu_b"), "{call:?}");
    let Message::UserBlocks(blocks) = results else {
        panic!("{results:?}");
    };
    let [Content::ToolResult(result)] = &blocks[..] else {
        panic!("{blocks:?}");
    };
    assert_eq!(result.content, REJECTED);
    assert_eq!(*prompt, from_lead("GO_ON"));
    let mail = team.take_mail().expect("the notices");
    assert_interrupted(&mail);
    assert_eq!(notices(&mail)[1]["result"], "ALPHA-TWO", "{mail}");
}

/// t-escape-mail: with mail waiting the lead is told of the interrupt all the same, and the
/// teammate goes on with that mail at once.
#[test]
fn an_interrupted_turn_is_told_while_mail_waits() {
    let (team, cancel) = team();
    team.send(Sender::Lead, "alpha", None, "GO_ON").unwrap();
    assert!(team.interrupt(ID));
    assert!(!cancel.is_cancelled(), "it stays on the team");
    team.turn_interrupted(ID);
    assert_interrupted(&team.take_mail().expect("the notice"));
    assert!(matches!(team.next(ID), Next::Prompt(mail) if mail.contains("\nGO_ON\n")));
    assert!(!team.members()[0].idle);
}

/// t-escape: Escape does nothing while no Turn runs, and does not reach the next one.
#[test]
fn a_teammate_at_rest_has_nothing_to_interrupt() {
    let (team, cancel) = team();
    team.turn_ended(ID, Ok("ALPHA-ONE"));
    assert!(!team.interrupt(ID));
    assert!(team.type_to(ID, "TYPED".into()));
    assert_eq!(team.next(ID), Next::Prompt("TYPED".into()));
    assert!(!cancel.of_turn().is_cancelled());
    assert!(!team.interrupt("nobody"));
}

/// Stopping the teammate stops its running Turn too, and one that would start after.
#[test]
fn a_stopped_teammate_has_no_running_turn() {
    let (team, cancel) = team();
    let turn = cancel.of_turn();
    assert!(!turn.is_cancelled());
    team.stop("alpha").expect("the teammate");
    assert!(turn.is_cancelled());
    cancel.begin_turn();
    assert!(cancel.of_turn().is_cancelled());
}

/// A refusal after which the request is sent again after somewhat more than a minute, a wait of
/// three stretches.
fn busy() -> TurnError {
    TurnError::Answered(Box::new(Refusal {
        status: 500,
        retry_after: Some("60".into()),
        ..Refusal::default()
    }))
}

/// Sends a request that is refused `refused` times on `interrupt`, on a clock of its own: `waits`
/// stands for each stretch of a wait, given which try failed, and takes no time.
fn sent_again(
    interrupt: &Interrupt,
    refused: usize,
    mut waits: impl FnMut(usize),
) -> Result<Reply, TurnError> {
    let tries = Cell::new(0);
    retry::send_with(
        interrupt,
        &mut |_, _| {
            tries.set(tries.get() + 1);
            match tries.get() <= refused {
                true => Err(busy()),
                false => Ok(says("ALPHA-ONE")),
            }
        },
        &mut |_| {},
        |_, _| {
            waits(tries.get());
            interrupt.is_set()
        },
    )
}

/// t-retry-message and t-retry-twice: a message to a teammate that waits to send its request
/// again ends that wait, and the request goes out at once; the wait after another refusal is a
/// whole one, though the message still waits for the Turn's end.
#[test]
fn a_message_ends_the_wait_for_the_next_try() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let stretches = RefCell::new(Vec::new());
    let requests = run(
        &mut actions,
        &mut own,
        vec![
            Box::new(|team, interrupt| {
                sent_again(interrupt, 2, |refused| {
                    stretches.borrow_mut().push(refused);
                    if refused == 1 {
                        team.send(Sender::Lead, "alpha", None, "GO_ON").unwrap();
                    }
                })
            }),
            answers(says("ALPHA-TWO")),
        ],
    );
    assert_eq!(stretches.into_inner(), [1, 2, 2, 2]);
    assert_eq!(requests[1].last(), Some(&from_lead("GO_ON")));
    let mail = team.take_mail().expect("the notices");
    assert_eq!(notices(&mail)[0].get("idleReason"), None, "{mail}");
}

/// t-retry-typed and t-retry-early: neither a line the person types nor a message that came before
/// the wait shortens it.
#[test]
fn a_typed_line_or_an_earlier_message_leaves_the_wait_as_it_is() {
    let (team, cancel) = team();
    let turn = cancel.of_turn();
    team.send(Sender::Lead, "alpha", None, "EARLY").unwrap();
    let mut stretches = 0;
    let reply = sent_again(&turn.interrupt, 1, |_| {
        stretches += 1;
        assert!(team.type_to(ID, "TYPED".into()));
    });
    assert!(reply.is_ok());
    assert_eq!(stretches, 3);
}

/// t-retry-shutdown: a request to shut down ends the wait as a message does.
#[test]
fn a_request_to_shut_down_ends_the_wait_for_the_next_try() {
    let (team, cancel) = team();
    let turn = cancel.of_turn();
    let mut stretches = 0;
    let reply = sent_again(&turn.interrupt, 1, |_| {
        stretches += 1;
        team.ask_to_shut_down(Sender::Lead, "alpha", None).unwrap();
    });
    assert!(reply.is_ok());
    assert_eq!(stretches, 1);
}

/// The wait itself ends at the message, not at its time.
#[test]
fn a_message_wakes_a_waiting_request() {
    let (team, cancel) = team();
    let turn = cancel.of_turn();
    let tries = Cell::new(0);
    let since = Instant::now();
    let reply = retry::send(
        // As a request that is watched for silence goes out.
        &turn.interrupt.apart(),
        &mut |_| {
            tries.set(tries.get() + 1);
            match tries.get() {
                1 => Err(busy()),
                _ => Ok(says("ALPHA-ONE")),
            }
        },
        &mut |_| {
            let team = team.clone();
            thread::spawn(move || {
                thread::sleep(STEP * 2);
                team.send(Sender::Lead, "alpha", None, "GO_ON").unwrap();
            });
        },
    );
    assert!(reply.is_ok());
    assert!(since.elapsed() < Duration::from_secs(20));
}

/// t-retry-escape: Escape during the wait ends it and the Turn, and nothing more is sent.
#[test]
fn escape_ends_the_wait_and_the_turn() {
    let (team, cancel) = team();
    let turn = cancel.of_turn();
    let reply = sent_again(&turn.interrupt, 1, |_| assert!(team.interrupt(ID)));
    assert_eq!(reply.unwrap_err(), TurnError::Interrupted);
    assert!(!cancel.is_cancelled());
}

/// Runs the teammate the lead started last with `replies` and stops it at the last of them: its
/// requests. A line is typed to it at the reply ALPHA-ONE, and its history is summarized before
/// the first Turn that finds no summary there.
fn summarized<'a>(
    actions: &mut Actions<&'a mut Memory>,
    own: &'a mut Memory,
    replies: Vec<Reply>,
) -> Vec<Request> {
    let team = actions.agents.team.clone();
    let mut replies = VecDeque::from(replies);
    let mut requests = Vec::new();
    let (mut worker, _, cancel) = actions.next_teammate(|| own).expect("a teammate");
    let due = |_: &_, history: &[Message], _| !matches!(history[0], Message::Summary(_));
    worker.agents.condense_when(Arc::new(due));
    let end = worker.run_agent(
        &cancel,
        &mut |request, _, _| {
            let reply = replies.pop_front().expect("no more requests");
            // Otherwise it would rest at the summary for good.
            let condensing = reply.text.contains("<summary>");
            assert_eq!(request.context.compacting, condensing, "{request:?}");
            requests.push(request);
            if reply.text == "ALPHA-ONE" {
                assert!(team.type_to(&id(&team), "TYPED".into()));
            }
            if replies.is_empty() {
                team.stop("alpha");
            }
            Ok(reply)
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::Unanswerable,
        &mut |_, _, _| None,
    );
    assert!(end.is_none(), "a teammate ends only when it is stopped");
    requests
}

/// t-compact-skill: the instructions of a Skill that the teammate loaded go with its requests
/// once its history is summarized, also after it was started again.
#[test]
fn a_loaded_skill_outlasts_the_summary() {
    let (mut main, mut own, mut again) = Default::default();
    let skill = Command {
        name: "probe".into(),
        description: "The probe's.".into(),
        aliases: vec![],
        hint: None,
        origin: Origin::User,
        fullscreen_only: false,
        file: Some(PromptFile {
            path: "probe".into(),
            skill: true,
            user_invocable: true,
            model_invocable: true,
            workflow: None,
        }),
    };
    let mut actions = lead(&mut main, Vec::new(), true).with_skills(
        Catalog::new(vec![skill], vec![], false),
        |_, _| {
            Ok(SkillPrompt {
                body: "SKILL_BODY".into(),
                declares_tools: false,
            })
        },
        |_, _| panic!("searched"),
    );
    launch(&mut actions, SPAWN, Vec::new());
    let replies = vec![
        uses("toolu_s", "Skill", r#"{"skill":"probe"}"#),
        says("ALPHA-ONE"),
        says("<summary>SUMMED_UP</summary>"),
        says("ALPHA-TWO"),
    ];
    let mut requests = summarized(&mut actions, &mut own, replies);
    send_to(&mut actions, "alpha", false);
    let replies = vec![says("ALPHA-THREE")];
    requests.extend(summarized(&mut actions, &mut again, replies));

    // Its history holds them until the summary takes its place.
    let holds = |text: &str| text.matches("SKILL_BODY").count();
    let held: Vec<(usize, usize)> = (requests.iter())
        .map(|request| {
            let environment = request.context.environment.as_deref();
            let messages = format!("{:?}", request.messages);
            (holds(&messages), holds(environment.unwrap()))
        })
        .collect();
    assert_eq!(held, [(0, 0), (1, 0), (1, 0), (0, 1), (0, 1)]);
}
