//! What a teammate goes on with (F12 R19 and R62, ticket 96;
//! fixtures/background/team-lifecycle-120x40.json, the cases named below, and
//! team-in-process-120x40.json, t-stop and t-fail2), with the Model's replies given directly: a
//! message after it stopped, the end of a command of its own, a job of its own, and what a Turn
//! that failed had written.

use super::*;
use crate::application::tools::{cron, StartAgents};
use crate::domain::action::ToolUse;
use crate::domain::permission::Mode;
use std::any::Any;
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// How long a test waits for a teammate that does not come to rest.
const LIMIT: Duration = Duration::from_secs(20);

/// The first teammate of a team as another thread sees it, and how many of its requests were
/// answered.
#[derive(Clone)]
pub(super) struct Seen {
    pub(super) team: Team,
    pub(super) answered: Arc<AtomicUsize>,
    pub(super) over: Arc<AtomicBool>,
}

impl Seen {
    /// Waits until its Turn ended after `answered` requests.
    pub(super) fn rests_after(&self, answered: usize) {
        let since = Instant::now();
        let rests = || {
            let members = self.team.members();
            self.answered.load(Ordering::SeqCst) >= answered && members.iter().any(|m| m.idle)
        };
        while !rests() && !self.over.load(Ordering::SeqCst) {
            if since.elapsed() > LIMIT {
                self.team.stop_all();
                panic!("the teammate does not rest after {answered} requests");
            }
            thread::sleep(STEP);
        }
    }
}

/// Runs the teammate the lead started last on `own` with `replies`, while `beside` runs on a
/// thread of its own: the messages of each of its requests. A request past the last reply stops
/// it.
fn work_beside<'a>(
    actions: &mut Actions<&'a mut Memory>,
    own: &'a mut Memory,
    replies: Vec<Result<Reply, TurnError>>,
    beside: impl FnOnce(Seen) + Send,
) -> Vec<Vec<Message>> {
    let seen = Seen {
        team: actions.agents.team.clone(),
        answered: Arc::default(),
        over: Arc::default(),
    };
    let mut replies = VecDeque::from(replies);
    let mut requests = Vec::new();
    thread::scope(|scope| {
        let other = seen.clone();
        scope.spawn(move || beside(other));
        work(actions, own, |request| {
            requests.push(request.messages);
            let reply = replies.pop_front().unwrap_or_else(|| {
                seen.team.stop_all();
                Err(TurnError::Interrupted)
            });
            seen.answered.fetch_add(1, Ordering::SeqCst);
            reply
        });
        seen.over.store(true, Ordering::SeqCst);
    });
    requests
}

/// [`work_beside`], with the teammate stopped by TaskStop once it rests after the last reply.
fn work_and_stop<'a>(
    actions: &mut Actions<&'a mut Memory>,
    own: &'a mut Memory,
    replies: Vec<Reply>,
) -> Vec<Vec<Message>> {
    let count = replies.len();
    let replies = replies.into_iter().map(Ok).collect();
    work_beside(actions, own, replies, |seen| {
        seen.rests_after(count);
        let mate = seen.team.members().pop().expect("the teammate");
        seen.team.stop(&mate.id);
    })
}

/// A round in which it writes `text` and reads a file that is not there.
fn reads(id: &str, text: &str) -> Reply {
    let read = call(id, "Read", r#"{"file_path":"none.txt"}"#);
    let blocks = vec![Content::Text(text.into()), Content::ToolUse(read)];
    reply(blocks, "tool_use")
}

/// The message `text` from `from` as the prompt that starts a stopped teammate again: under the
/// description of its launch, whatever the send says of itself, and without a colour (t-peer).
fn resuming(from: &str, text: &str) -> Message {
    Message::User(format!(
        "<teammate-message teammate_id=\"{from}\" summary=\"Worker Alpha\">\n{text}\n\
         </teammate-message>"
    ))
}

/// What the answer to a send says that started `alpha` again from `prior` messages.
fn resumed(prior: usize) -> String {
    format!(
        "Teammate \"alpha\" was not running; resumed it as an in-process teammate with {prior} \
         prior messages and your message as its next prompt."
    )
}

/// a stopped teammate resumes on a message (t-stop and t-x-idle): the answer of the send tells
/// it, the teammate keeps its agent ID, its name and its colour under a new Task ID, and its
/// next request holds its history and the message.
#[test]
fn a_stopped_teammate_resumes_on_a_message() {
    let (mut main, mut own, mut again) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let before = team.members().remove(0);
    let replies = vec![reads("toolu_r", "TEXT_ONE"), says("ALPHA-ONE")];
    let first = work_and_stop(&mut actions, &mut own, replies);
    assert!(team.is_empty());

    let answer = send_to(&mut actions, "alpha", false);
    assert_eq!(answer["success"], true, "{answer}");
    // Its task, the round, and its final message.
    assert_eq!(answer["message"], resumed(4), "{answer}");
    assert_eq!(answer["pin"]["id"], before.id.as_str(), "{answer}");
    assert_eq!(answer["pin"]["name"], "alpha", "{answer}");
    assert_eq!(answer["pin"]["ref"].as_str().map(str::len), Some(6));
    assert_eq!(answer.as_object().unwrap().len(), 3, "{answer}");
    let row = messaging::shown(&answer.to_string());
    assert_eq!(row, Some(resumed(4)));
    let after = team.members().remove(0);
    assert_eq!(
        (&after.id, &after.name, after.colour, &after.description),
        (&before.id, &before.name, before.colour, &before.description)
    );
    assert_ne!(after.task, before.task);
    assert!(!after.idle && after.started > before.started);
    // Neither listing gives its type any more.
    let list = actions.list_agents_text();
    assert!(
        list.contains("\n  [running]  ·  alpha  ·  started "),
        "{list}"
    );
    let asked = call("toolu_l", "ListAgents", "{}");
    let list = actions.run_messaging(&asked, Grant::Mode).0.content;
    assert!(list.contains("]  ·  running  ·  started "), "{list}");

    let second = work_and_stop(&mut actions, &mut again, vec![says("ALPHA-TWO")]);
    let last = first.last().unwrap();
    assert_eq!(second[0][..last.len()], last[..]);
    let [said, prompt] = &second[0][last.len()..] else {
        panic!("{second:?}");
    };
    assert!(format!("{said:?}").contains("ALPHA-ONE"), "{said:?}");
    assert_eq!(*prompt, resuming("team-lead", "MARKER"));
    let mail = team.take_mail().unwrap();
    assert_eq!(notices(&mail)[1]["result"], "ALPHA-TWO", "{mail}");
}

/// t-x-busy: one stopped in its Turn keeps the rounds it finished, the request that was out not
/// among them, and nothing says that it was interrupted.
#[test]
fn a_teammate_stopped_in_its_turn_resumes_from_its_last_round() {
    let (mut main, mut own, mut again) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let mut requests = Vec::new();
    work(&mut actions, &mut own, |request| {
        requests.push(request.messages);
        match requests.len() {
            1 => Ok(reads("toolu_r", "TEXT_ONE")),
            _ => {
                team.stop("alpha");
                Err(TurnError::Interrupted)
            }
        }
    });
    let answer = send_to(&mut actions, "alpha", false);
    assert_eq!(answer["message"], resumed(3), "{answer}");
    let second = work_and_stop(&mut actions, &mut again, vec![says("ALPHA-TWO")]);
    let (kept, new) = second[0].split_at(second[0].len() - 1);
    assert_eq!(kept, requests[1]);
    assert_eq!(new, [resuming("team-lead", "MARKER")]);
}

/// t-approved: one that approved its shutdown is resumed as one that was stopped is, with the
/// approval in its history. That it had shut down waits while nobody is on the team, and is told
/// once in the Turn after the one that resumed it, before what it does then.
#[test]
fn a_teammate_that_approved_its_shutdown_resumes_on_a_message() {
    let (mut main, mut own, mut again) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let (_, request) = team
        .ask_to_shut_down(Sender::Lead, "alpha", None)
        .expect("alpha is asked");
    let approval = json!({"to": "team-lead", "message":
        {"type": "shutdown_response", "request_id": request, "approve": true}});
    let mut sent = 0;
    work(&mut actions, &mut own, |_| {
        sent += 1;
        Ok(match sent {
            1 => says("ALPHA-ONE"),
            _ => uses("toolu_y", "SendMessage", &approval.to_string()),
        })
    });
    assert!(team.is_empty());
    let mail = team.take_mail().expect("the approval");
    assert!(mail.contains("shutdown_approved"), "{mail}");
    assert!(!mail.contains("has shut down"), "{mail}");
    assert!(!team.has_mail());
    let answer = send_to(&mut actions, "alpha", false);
    // Its task, its message, the request, the approval's call and its result.
    assert_eq!(answer["message"], resumed(5), "{answer}");
    assert!(team.has_mail());
    let mut mail = None;
    let back = vec![Ok(says("ALPHA-BACK"))];
    let second = work_beside(&mut actions, &mut again, back, |seen| {
        seen.rests_after(1);
        mail = seen.team.take_mail();
        assert!(!seen.team.has_mail());
        seen.team.stop("alpha");
    });
    let told = notices(&mail.expect("what the lead is told"));
    assert_eq!(told.len(), 2, "{told:?}");
    let gone = json!({"type": "teammate_terminated", "message": "alpha has shut down."});
    assert_eq!(told[0], gone);
    assert_eq!(told[1]["result"], "ALPHA-BACK", "{told:?}");
    assert_eq!(second[0].len(), 6);
    assert!(format!("{:?}", second[0][4]).contains("toolu_y"));
    assert_eq!(second[0][5], resuming("team-lead", "MARKER"));
}

/// The requests of the teammates that [`start_once`] ran.
type Ran = Arc<Mutex<Vec<Vec<Message>>>>;

/// Starts each teammate for one request, in which it is stopped, and keeps that in `with`.
fn start_once<'a>(parent: &mut Actions<&'a mut Memory>, with: &mut (dyn Any + Send)) {
    let ran = with.downcast_ref::<Ran>().expect("where to keep them");
    let team = parent.agents.team.clone();
    let effects = || -> &'a mut Memory { Box::leak(Box::default()) };
    while let Some((mut worker, task, cancel)) = parent.next_teammate(effects) {
        worker.run_agent(
            &cancel,
            &mut |request, _, _| {
                ran.lock().unwrap().push(request.messages);
                team.stop(&task.task.id);
                Ok(says("ONE"))
            },
            &mut |_, _| Ok(()),
            &mut |_, _| Answer::Unanswerable,
            &mut |_, _, _| None,
        );
    }
}

/// t-peer: another teammate's message resumes one too, on a thread of its own, and the notice of
/// the sender's Turn tells the send.
#[test]
fn another_teammates_message_resumes_a_stopped_one() {
    let (mut main, mut own, mut sender) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    work_and_stop(&mut actions, &mut own, vec![says("ALPHA-ONE")]);
    launch(&mut actions, &SPAWN.replace("alpha", "beta"), Vec::new());
    let ran = Ran::default();
    let start: StartAgents<&mut Memory> = start_once;
    actions.start_teammates_with(start, Box::new(ran.clone()));
    let team = actions.agents.team.clone();
    let note = r#"{"to":"alpha","summary":"a note","message":"FROM_BETA"}"#;
    let requests = work_and_stop(
        &mut actions,
        &mut sender,
        vec![uses("toolu_s", "SendMessage", note), says("BETA-ONE")],
    );
    let answered = format!("{:?}", requests[1]);
    assert!(
        answered.contains("was not running; resumed it"),
        "{answered}"
    );
    let ran = ran.lock().unwrap();
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].last(), Some(&resuming("beta", "FROM_BETA")));
    let mail = team.take_mail().unwrap();
    let told = notices(&mail);
    let beta = told.iter().find(|notice| notice["from"] == "beta");
    assert_eq!(beta.unwrap()["summary"], "[to alpha] a note", "{mail}");
}

/// t-renamed: a message to the name goes to the teammate that has it now, and one to the agent ID
/// of the one that had it before too (chunk-nkgzbsyw.js, `agent-evicted`; read from source,
/// unmeasured).
#[test]
fn a_message_reaches_the_teammate_that_has_the_name_now() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let before = team.members().remove(0).id;
    work_and_stop(&mut actions, &mut own, vec![says("ALPHA-ONE")]);
    launch(&mut actions, SPAWN, Vec::new());
    let now = team.members().remove(0).id;
    assert_ne!(before, now);
    for to in ["alpha", before.as_str()] {
        let answer = send_to(&mut actions, to, false);
        assert_eq!(answer["routing"]["target"], "@alpha", "{to}: {answer}");
        assert!(matches!(team.next(&now), Next::Prompt(_)), "{to}");
    }
    assert_eq!(team.members().len(), 1);
}

/// A message to its agent ID, or to its name in another letter case or spacing, starts a stopped
/// teammate again too (chunk-xs97k5af.js `me`; read from source, unmeasured).
#[test]
fn a_stopped_teammate_is_found_by_its_agent_id_and_in_any_spelling() {
    for spelling in [None, Some("Alpha"), Some(" ALPHA ")] {
        let (mut main, mut own) = Default::default();
        let mut actions = lead(&mut main, Vec::new(), true);
        launch(&mut actions, SPAWN, Vec::new());
        let team = actions.agents.team.clone();
        let id = team.members().remove(0).id;
        work_and_stop(&mut actions, &mut own, vec![says("ALPHA-ONE")]);
        let to = spelling.unwrap_or(&id);
        let answer = send_to(&mut actions, to, false);
        assert_eq!(answer["message"], resumed(2), "{to}: {answer}");
        assert_eq!(team.members().remove(0).id, id, "{to}");
    }
}

/// The Session is left while a message waits for the run of the stopped teammate to end: nobody
/// could stop what the message started then, so it starts nothing, and its sender is told.
#[test]
fn a_teammate_is_not_resumed_into_a_session_that_is_left_meanwhile() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    work_and_stop(&mut actions, &mut own, vec![says("ALPHA-ONE")]);
    let team = actions.agents.team.clone();
    // It was stopped, and a tool still holds the end of its run.
    let run = team.left("alpha").expect("alpha left").1;
    let kept = run.take_kept(Duration::ZERO).expect("its run");
    run.reopen(Instant::now());
    let answer = thread::scope(|scope| {
        scope.spawn(|| {
            let since = Instant::now();
            // A send holds this from before it looks for alpha until its answer is ready.
            while team.1.try_lock().is_ok() && since.elapsed() < LIMIT {
                thread::yield_now();
            }
            // Time to find alpha and wait for it. A slower send finds nobody, which ends the same.
            thread::sleep(STEP);
            team.stop_all();
            run.keep(kept);
            run.close();
        });
        send_to(&mut actions, "alpha", false)
    });
    assert_eq!(answer["success"], false, "{answer}");
    assert!(actions.agents.mates.is_empty(), "nothing is to start");
    assert!(team.is_empty());
}

/// A team of another Session resumes nobody of this one: /clear ends the roster with those that
/// left it.
#[test]
fn a_teammate_of_a_cleared_session_is_not_resumed() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    work_and_stop(&mut actions, &mut own, vec![says("ALPHA-ONE")]);
    actions.clear_session();
    let answer = send_to(&mut actions, "alpha", false);
    assert_eq!(answer["success"], false, "{answer}");
    assert!(actions.agents.team.is_empty());
}

/// t-command-next: the end of a teammate's own background command does not wake it while it is
/// idle. The next Turn's first request does not hold it either: it comes with the results of the
/// next tool round, once, as it does while it works (t-command-busy).
#[test]
fn the_end_of_its_command_reaches_a_teammate_at_its_next_tool_round_once() {
    let ended = Rc::new(Cell::new(false));
    let (mut main, mut own): (Memory, Memory) = Default::default();
    own.release = Some(ended.clone());
    let mut actions = lead(&mut main, Vec::new(), true);
    actions.set_mode(Mode::BypassPermissions);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let sleep = r#"{"command":"sleep 4","description":"Wait and speak","run_in_background":true}"#;
    let mut replies = VecDeque::from([
        uses("toolu_c", "Bash", sleep),
        says("ALPHA-ONE"),
        reads("toolu_r", "TEXT_ONE"),
        reads("toolu_s", "TEXT_TWO"),
        says("ALPHA-HEARD"),
    ]);
    let mut requests: Vec<Vec<Message>> = Vec::new();
    let seen = Seen {
        team: team.clone(),
        answered: Arc::default(),
        over: Arc::default(),
    };
    thread::scope(|scope| {
        let other = seen.clone();
        scope.spawn(move || {
            other.rests_after(2);
            // Its command has ended by now. It looks at its mail four times, stays idle and sends
            // nothing.
            thread::sleep(STEP * 4);
            assert!(other.team.members().iter().all(|member| member.idle));
            assert_eq!(other.answered.load(Ordering::SeqCst), 2);
            (other.team).send(Sender::Lead, "alpha", None, "AFTER_END");
            other.rests_after(5);
            other.team.stop("alpha");
        });
        work(&mut actions, &mut own, |request| {
            requests.push(request.messages);
            if requests.len() == 2 {
                ended.set(true);
            }
            let reply = replies.pop_front().expect("no more requests");
            seen.answered.fetch_add(1, Ordering::SeqCst);
            Ok(reply)
        });
        seen.over.store(true, Ordering::SeqCst);
    });
    let told = |request: &Vec<Message>| {
        let ends = request.iter().filter(|message| {
            matches!(message, Message::System(text)
                if text.contains("<status>completed</status>") && text.contains("Wait and speak"))
        });
        ends.count()
    };
    let told: Vec<usize> = requests.iter().map(told).collect();
    assert_eq!(told, [0, 0, 0, 1, 1]);
    assert!(matches!(requests[3].last(), Some(Message::System(_))));
}

/// A recorded case, the answers to the requests of its Turn, and the text its notice tells.
type Failing = (&'static str, Vec<Result<Reply, TurnError>>, Option<String>);

/// t-fail-round: the notice of a Turn that failed carries the last text of its rounds, cut as a
/// final message is.
#[test]
fn the_notice_of_a_failed_turn_carries_what_it_wrote_last() {
    let refused = || Err(TurnError::Failed("PROBE_FAILURE".into()));
    let to_lead = r#"{"to":"team-lead","summary":"a note","message":"FOR_LEAD"}"#;
    let to_nobody = r#"{"to":"nobody","summary":"a note","message":"FOR_NOBODY"}"#;
    let with = |text: &str, to: &str| {
        let send = call("toolu_m", "SendMessage", to);
        let blocks = vec![Content::Text(text.into()), Content::ToolUse(send)];
        reply(blocks, "tool_use")
    };
    let (one, two) = (
        || Ok(reads("toolu_a", "TEXT_ONE")),
        || Ok(reads("toolu_b", "TEXT_TWO")),
    );
    let silent = || Ok(uses("toolu_c", "Read", r#"{"file_path":"none.txt"}"#));
    let long = "x".repeat(5_000);
    let cases: Vec<Failing> = vec![
        ("t-fail-round", vec![one(), two()], Some("TEXT_TWO".into())),
        (
            "a round without a text",
            vec![one(), silent()],
            Some("TEXT_ONE".into()),
        ),
        // The lead has the message it sent, so nothing is told of what it wrote with it or before.
        ("t-fail-told", vec![one(), Ok(with("TOLD", to_lead))], None),
        (
            "a text after the message",
            vec![Ok(with("TOLD", to_lead)), two()],
            Some("TEXT_TWO".into()),
        ),
        (
            "a message that reached nobody",
            vec![Ok(with("TOLD", to_nobody))],
            Some("TOLD".into()),
        ),
        ("no round", Vec::new(), None),
        (
            "a long text",
            vec![Ok(reads("toolu_l", &long))],
            Some(cut(&long, RESULT) + CUT),
        ),
    ];
    for (name, mut replies, told) in cases {
        let (mut main, mut own) = Default::default();
        let mut actions = lead(&mut main, Vec::new(), true);
        launch(&mut actions, SPAWN, Vec::new());
        let team = actions.agents.team.clone();
        replies.push(refused());
        let count = replies.len();
        work_beside(&mut actions, &mut own, replies, |seen| {
            seen.rests_after(count);
            seen.team.stop("alpha");
        });
        let mail = team.take_mail().unwrap();
        let notices = notices(&mail);
        let failed = notices.last().unwrap();
        assert_eq!(failed["idleReason"], "failed", "{name}: {mail}");
        assert_eq!(failed["failureReason"], "PROBE_FAILURE", "{name}: {mail}");
        assert_eq!(failed["result"].as_str(), told.as_deref(), "{name}");
    }
}

/// t-fail-first: a Turn that fails before it wrote anything is told without the text of the one
/// before it.
#[test]
fn a_failed_turn_is_not_told_with_the_text_of_an_earlier_one() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let failed = Err(TurnError::Failed("PROBE_FAILURE".into()));
    let replies = vec![Ok(says("ALPHA-ONE")), failed];
    work_beside(&mut actions, &mut own, replies, |seen| {
        seen.rests_after(1);
        (seen.team).send(Sender::Lead, "alpha", None, "GO_ON");
        seen.rests_after(2);
        seen.team.stop("alpha");
    });
    let mail = team.take_mail().unwrap();
    let told = notices(&mail);
    assert_eq!(told.len(), 2, "{mail}");
    assert_eq!(told[1]["idleReason"], "failed", "{mail}");
    assert!(told[1].get("result").is_none(), "{mail}");
}

/// The result of the Cron `call` on `actions`, once its check let it through, or why not.
fn cron_call(actions: &mut Actions<&mut Memory>, call: &ToolUse) -> Result<String, String> {
    match actions.cron_check(call) {
        Ok(()) => Ok(actions.run_cron(call, Grant::Mode).0.content),
        Err(refused) => Err(refused.unwrap_or_default()),
    }
}

fn job(prompt: &str, recurring: bool) -> ToolUse {
    let input = json!({"cron": "* * * * *", "prompt": prompt, "recurring": recurring});
    call("toolu_j", "CronCreate", &input.to_string())
}

fn listed(actions: &mut Actions<&mut Memory>) -> String {
    cron_call(actions, &call("toolu_l", "CronList", "{}")).unwrap()
}

/// The ID in the result `made` of a CronCreate call.
fn made_id(made: &str) -> String {
    let words = made.split_whitespace();
    let mut id = words.skip_while(|word| !["task", "job"].contains(word));
    id.nth(1).unwrap().to_owned()
}

/// t-cron and t-cron-busy: a job a teammate makes runs in the teammate, as a prompt of its own
/// that says who wrote it, and not in the main conversation. One that is due while the teammate
/// works waits for the end of its Turn, which is told as any other.
#[test]
fn a_teammates_job_runs_in_the_teammate_once_its_turn_is_over() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let (mut worker, _, cancel) = actions.next_teammate(|| &mut own).expect("a teammate");
    let mut requests: Vec<Vec<Message>> = Vec::new();
    let load = r#"{"query":"select:CronCreate"}"#;
    let create = job("JOB_ALPHA", false).input;
    let create = Value::Object(create).to_string();
    worker.run_agent(
        &cancel,
        &mut |request, _, _| {
            requests.push(request.messages);
            Ok(match requests.len() {
                1 => uses("toolu_t", "ToolSearch", load),
                2 => uses("toolu_j", "CronCreate", &create),
                3 => {
                    // The shell looks at the jobs while the teammate works.
                    let at = actions.next_scheduled().expect("its job").ceil() as i64;
                    assert_eq!(actions.due_scheduled(at - 1), None);
                    assert!(listed(&mut actions).contains("JOB_ALPHA"));
                    assert_eq!(actions.due_scheduled(at), None);
                    assert_eq!(listed(&mut actions), "No scheduled jobs.");
                    says("ALPHA-ONE")
                }
                _ => {
                    team.stop("alpha");
                    says("ALPHA-JOB")
                }
            })
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::Unanswerable,
        &mut |_, _, _| None,
    );
    assert_eq!(requests.len(), 4);
    let Some(Message::User(prompt)) = requests[3].last() else {
        panic!("{:?}", requests[3]);
    };
    assert!(prompt.starts_with("<system-reminder>\n"), "{prompt}");
    assert!(
        prompt.ends_with("\n\nJOB_ALPHA\n</system-reminder>"),
        "{prompt}"
    );
    // The facts of the comparator's words: not the user's, and nobody agreed to anything.
    for fact in ["CronCreate", "not the user", "approval"] {
        assert!(prompt.contains(fact), "{fact}: {prompt}");
    }
    let mail = team.take_mail().unwrap();
    assert_eq!(notices(&mail)[0]["idleReason"], "available", "{mail}");
}

/// t-cron-stopped: the job of a teammate that left runs nowhere. It is listed until it is due,
/// and is gone then.
#[test]
fn the_job_of_a_teammate_that_left_runs_nowhere() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let (mut worker, _, _) = actions.next_teammate(|| &mut own).expect("a teammate");
    cron_call(&mut worker, &job("JOB_ALPHA", true)).unwrap();
    cron_call(&mut actions, &job("JOB_LEAD", true)).unwrap();
    actions.agents.team.stop("alpha");
    assert!(listed(&mut actions).contains("JOB_ALPHA"));
    let at = cron::now() + 180_000;
    assert_eq!(actions.due_scheduled(at).unwrap().prompt, "JOB_LEAD");
    assert_eq!(actions.due_scheduled(at), None);
    let left = listed(&mut actions);
    assert!(!left.contains("JOB_ALPHA"), "{left}");
    assert!(left.contains("JOB_LEAD"), "{left}");
}

/// t-cron-own: a teammate lists and cancels its own jobs alone, those its sub-agents made for it
/// among them, and none that is to outlast the Session, which it does not. The lead lists and
/// cancels them all.
#[test]
fn a_teammate_has_its_own_jobs_alone() {
    let (mut main, mut own) = Default::default();
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let (mut worker, _, _) = actions.next_teammate(|| &mut own).expect("a teammate");
    let leads = made_id(&cron_call(&mut actions, &job("JOB_LEAD", false)).unwrap());
    let alphas = made_id(&cron_call(&mut worker, &job("JOB_ALPHA", false)).unwrap());
    let list = listed(&mut worker);
    assert!(list.contains("JOB_ALPHA") && !list.contains("JOB_LEAD"));
    let list = listed(&mut actions);
    assert!(list.contains("JOB_ALPHA") && list.contains("JOB_LEAD"));

    let mut durable = job("JOB_KEPT", false);
    durable.input.insert("durable".into(), true.into());
    let refused = cron_call(&mut worker, &durable).unwrap_err();
    assert!(
        refused.contains("teammate") && refused.contains("durable"),
        "{refused}"
    );
    let cancel = |id: &str| call("toolu_d", "CronDelete", &json!({"id": id}).to_string());
    let refused = cron_call(&mut worker, &cancel(&leads)).unwrap_err();
    assert!(
        refused.contains(&leads) && refused.contains("another agent"),
        "{refused}"
    );
    assert!(listed(&mut actions).contains("JOB_LEAD"));
    cron_call(&mut actions, &cancel(&alphas)).unwrap();
    assert_eq!(listed(&mut worker), "No scheduled jobs.");
}
