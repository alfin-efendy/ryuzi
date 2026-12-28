//! The yes that lets sub-agents go to another Provider, against two recording Providers and an
//! in-memory credential store (ADR 0100).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

use serde_json::json;

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::openai::OpenAi;
use crate::adapters::output::recording::Recording;
use crate::application::combo::Combo;

const HOME_KEY: &str = "test-home-key";
const AWAY_KEY: &str = "test-away-key";
const NEVER: &dyn Fn() -> bool = &|| false;

/// A chat whose conversation runs on `home`, with a prompt sent, and that also has access to
/// `away`.
struct Two {
    chat: Chat,
    home: Arc<Recording>,
    away: Arc<Recording>,
    outgoing: Arc<Outgoing>,
    models: Models,
}

fn wording(refused: &Refused) -> String {
    match refused {
        Refused::Consent { model, .. } => format!("UNANSWERED {}", model.qualified()),
        Refused::Unresolved(why) => format!("UNRESOLVED {why:?}"),
    }
}

fn two(person: bool) -> Two {
    two_with(person, |_| {})
}

/// As [`two`], the chat `ready` before its first prompt.
fn two_with(person: bool, ready: impl FnOnce(&mut Chat)) -> Two {
    let home = Recording::new("home", "Home", &["main", "small-haiku"], Some("main")).shared();
    let away = Recording::new("away", "Away", &["far", "far-haiku"], None).shared();
    let store = Memory::default()
        .with("home", Credential::api_key(HOME_KEY))
        .with("away", Credential::api_key(AWAY_KEY));
    let other = Recording::new("other", "Other", &["third"], None).shared();
    let providers: Vec<Arc<dyn Provider>> = vec![home.clone(), away.clone(), other];
    let mut chat = Chat::new(providers, Box::new(store));
    chat.set_session_id("first");
    chat.login("home").unwrap();
    chat.login("away").unwrap();
    ready(&mut chat);
    let outgoing = Arc::new(chat.submit("MAIN PROMPT").unwrap());
    let models = chat.agent_models(&outgoing, wording, person);
    Two {
        chat,
        home,
        away,
        outgoing,
        models,
    }
}

impl Two {
    fn to(&self, selected: &str) -> Arc<Destination> {
        (self.models)(selected).unwrap().to.unwrap()
    }

    /// The sub-agent `id` on the Model `selected`.
    fn agent(&self, id: &str, selected: &str) -> AgentTurn {
        let picked = (self.models)(selected).unwrap();
        AgentTurn::chosen(id.into(), Some(picked.id), None).toward(picked.to)
    }

    /// Waits, on a thread of its own, for the route to `to`.
    fn wait(&self, to: &Arc<Destination>, who: &str) -> Receiver<Result<Route, Denial>> {
        self.wait_in(to, who, None)
    }

    /// As [`Two::wait`], for an agent of the workflow run that the call `run` launched, if any.
    fn wait_in(
        &self,
        to: &Arc<Destination>,
        who: &str,
        run: Option<&str>,
    ) -> Receiver<Result<Route, Denial>> {
        let (elsewhere, to) = (self.chat.elsewhere().clone(), to.clone());
        let agent = Leaving {
            kind: who.into(),
            run: run.map(str::to_owned),
            ..Leaving::default()
        };
        let (send, answered) = mpsc::channel();
        thread::spawn(move || {
            let _ = send.send(elsewhere.reach(&to, agent, Mode::BypassPermissions, NEVER));
        });
        answered
    }

    fn asked(&self) -> Release {
        for _ in 0..500 {
            if let Some(release) = self.chat.elsewhere().question() {
                return release;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("nothing was asked");
    }

    /// Lets the sub-agents go to `away`.
    fn allow(&self) {
        let waiting = self.wait(&self.to("away::far"), "first");
        self.chat.answer_elsewhere(&self.asked(), true);
        assert!(waiting.recv().unwrap().is_ok());
    }

    /// Opens the route of `agent`, which was allowed before.
    fn go(&self, agent: &AgentTurn) {
        let route = self.chat.elsewhere().reach(
            agent.to().unwrap(),
            Leaving::default(),
            Mode::Default,
            NEVER,
        );
        agent.go(route.ok().unwrap());
    }
}

fn send(outgoing: &Outgoing, agent: &AgentTurn, messages: Vec<Message>) -> Result<(), TurnError> {
    let request = Request {
        model: String::new(),
        messages,
        tools: Vec::new(),
        context: Arc::default(),
    };
    let interrupt = Interrupt::default();
    (outgoing.isolated(request, Some(agent), &mut |_| {}, &interrupt)).map(drop)
}

fn task(text: &str) -> Vec<Message> {
    vec![Message::User(text.into())]
}

fn refusal(result: Result<Route, Denial>) -> String {
    match result.err() {
        Some(Denial::Refused(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

/// Before the yes a sub-agent sends nothing anywhere, also not to the conversation's Provider;
/// after it, its own conversation and its helpers' requests go to the other Provider alone, with
/// that Provider's key.
#[test]
fn a_sub_agent_sends_nothing_before_the_yes_and_its_own_conversation_after_it() {
    let two = two(true);
    let agent = two.agent("a1", "away::far");
    let refused = send(&two.outgoing, &agent, task("TASK")).unwrap_err();
    assert_eq!(refused, TurnError::Failed("UNANSWERED away::far".into()));
    assert!(two.home.requests().is_empty() && two.away.requests().is_empty());

    two.allow();
    two.go(&agent);
    let thinking = |origin: &str| Content::Thinking {
        thinking: format!("THOUGHT ON {origin}"),
        signature: "signed".into(),
        origin: Some([origin.into(), String::new()]),
        took: None,
    };
    let mut messages = task("TASK");
    messages.push(Message::AssistantBlocks(vec![
        thinking("home"),
        thinking("away"),
        Content::Text("SAID".into()),
    ]));
    send(&two.outgoing, &agent, messages).unwrap();
    send(&two.outgoing, &agent.helper().unwrap(), task("PAGE")).unwrap();

    assert!(two.home.requests().is_empty());
    assert_eq!(two.away.keys(), [AWAY_KEY, AWAY_KEY]);
    let sent = two.away.requests();
    assert!(sent.iter().all(|request| request.model == "far"));
    let all = format!("{sent:?}");
    assert!(!all.contains("MAIN PROMPT") && !all.contains("THOUGHT ON home"));
    assert!(all.contains("THOUGHT ON away") && all.contains("PAGE"));

    // What it starts itself goes on beside it, with nothing of the conversation.
    let own = two.outgoing.for_agent(&agent);
    assert_eq!((own.recipient(), own.model().id.as_str()), ("away", "far"));
    assert!(!format!("{:?}", own.request).contains("MAIN PROMPT"));
    assert_eq!(two.outgoing.answering_for(Some(&agent)), "away");
    assert_eq!(
        two.outgoing.told(&two.outgoing.agent_route(&agent)),
        "away::far"
    );
}

/// The yes is for the sub-agents alone: the conversation still needs its own consent.
#[test]
fn a_yes_for_sub_agents_is_none_for_the_conversation() {
    let mut two = two(true);
    two.allow();
    two.chat.finish("An answer.");
    assert!(matches!(
        two.chat.choose("away::far"),
        Ok(Choice::Confirm(_))
    ));
    two.chat.cancel();
    assert!(matches!(
        two.chat.choose_headless("away::far"),
        Err(Refused::Consent { .. })
    ));
}

/// The Combo `team` with a target on each of `providers`.
fn team(providers: &[&str]) -> Combo {
    let target = |provider: &&str| json!({"provider": provider, "account": "a", "model": "m"});
    let targets: Vec<_> = providers.iter().map(target).collect();
    let settings = json!({"combos": {"team": {"strategy": "priority", "targets": targets}}});
    let mut combos = crate::application::combo::parse_combos(&settings).unwrap();
    combos.remove("team").unwrap()
}

/// A no leaves an emptied conversation on its Combo, which another Model would end.
#[test]
fn a_refused_model_leaves_the_combo_as_it_was() {
    let mut two = two(true);
    two.chat.finish("An answer.");
    two.chat.restore(Vec::new());
    let key = Credential::api_key(HOME_KEY);
    two.chat.select_combo(team(&["home"]), vec![key]).unwrap();
    let before = two.chat.active().cloned();
    two.chat.expect_reports(true);
    assert!(matches!(
        two.chat.choose("away::far"),
        Ok(Choice::Confirm(_))
    ));
    assert_eq!(two.chat.combo_name(), Some("team"));
    two.chat.cancel();
    assert_eq!(two.chat.combo_name(), Some("team"));
    assert_eq!(two.chat.active(), before.as_ref());
    two.chat.choose("away::far").unwrap();
    two.chat.confirm().unwrap();
    assert_eq!(two.chat.combo_name(), None);
}

/// Of what waits for the next prompt, a note of the conversation is asked about in an emptied one,
/// and a folder that the person added is not. With history the note goes with the same prompt.
#[test]
fn a_waiting_note_is_asked_about_and_a_folder_is_not() {
    let mut two = two(true);
    two.chat.finish("An answer.");
    two.chat.add_directory(Path::new("added"));
    two.chat.restore(Vec::new());
    assert!(matches!(
        two.chat.choose("away::far"),
        Ok(Choice::Selected(_))
    ));
    two.chat.append_local(Message::User("More.".into()));
    two.chat
        .note_prompt_context(Message::System("A note.".into()));
    for (history, reports) in [(1, false), (0, true)] {
        let Ok(Choice::Confirm(consent)) = two.chat.choose("home::main") else {
            panic!("no question with {history} messages");
        };
        assert_eq!((consent.messages, consent.reports), (history, reports));
        two.chat.cancel();
        two.chat.restore(Vec::new());
    }
}

/// A Combo is asked about for the Providers alone that an emptied conversation is not on, and
/// only while earlier work has something to report.
#[test]
fn a_combo_names_the_providers_that_reports_would_go_to() {
    let mut two = two(true);
    two.chat.finish("An answer.");
    two.chat.restore(Vec::new());
    let all = team(&["home", "away", "other"]);
    assert_eq!(two.chat.combo_reports_to(&all), [""; 0]);
    two.chat.expect_reports(true);
    assert_eq!(two.chat.combo_reports_to(&all), ["Away", "Other"]);
    assert_eq!(two.chat.combo_reports_to(&team(&["home"])), [""; 0]);
}

/// Several sub-agents that wait for one Provider share a question. A no refuses them all, with a
/// reason that names the Provider; a yes holds from then on.
#[test]
fn waiting_sub_agents_share_one_question() {
    let two = two(true);
    let to = two.to("away::far");
    let waiting: Vec<_> = (["one", "two", "three"].iter())
        .map(|who| {
            let waits = two.wait(&to, who);
            two.asked();
            waits
        })
        .collect();
    let first = two.asked();
    assert_eq!(first.agent.kind, "one");
    thread::sleep(Duration::from_millis(100));
    assert_eq!(two.asked(), first);
    two.chat.answer_elsewhere(&first, false);
    for answered in waiting {
        let why = refusal(answered.recv().unwrap());
        assert!(why.contains("Away (away::far)"), "{why}");
        assert!(why.contains("Nothing was sent"), "{why}");
    }
    assert_eq!(two.chat.elsewhere().question(), None);

    two.chat.elsewhere().prompted();
    let again = two.wait(&to, "four");
    let second = two.asked();
    assert_ne!(second.id, first.id);
    // The answer to a question that is gone changes nothing.
    two.chat.answer_elsewhere(&first, true);
    assert_eq!(two.asked(), second);
    two.chat.answer_elsewhere(&second, true);
    assert!(again.recv().unwrap().is_ok());
    let elsewhere = two.chat.elsewhere();
    let other = two.to("away::far-haiku");
    assert!((elsewhere.reach(&other, Leaving::default(), Mode::DontAsk, NEVER)).is_ok());
}

/// A no holds: for a call until the person's next prompt, for a workflow's agents until their run
/// ends, whatever comes meanwhile. What comes under it is refused at once, in the same words; the
/// other one, and another run, are asked about.
#[test]
fn a_no_holds_until_the_next_prompt_or_for_its_workflow_run() {
    let mut two = two(true);
    let to = two.to("away::far");
    let at_once = |two: &Two, run: Option<&str>| {
        let answered = two.wait_in(&to, "later", run);
        let answered = answered.recv_timeout(Duration::from_secs(5));
        assert_eq!(two.chat.elsewhere().question(), None, "{run:?}");
        refusal(answered.unwrap())
    };
    let said_no = |two: &Two, run: Option<&str>| {
        let waiting = two.wait_in(&to, "first", run);
        two.chat.answer_elsewhere(&two.asked(), false);
        refusal(waiting.recv().unwrap())
    };
    let why = said_no(&two, None);
    assert_eq!(at_once(&two, None), why);
    assert_eq!(said_no(&two, Some("toolu_run")), why);
    assert_eq!(at_once(&two, Some("toolu_run")), why);
    said_no(&two, Some("toolu_other"));

    two.chat.elsewhere().prompted();
    said_no(&two, None);
    assert_eq!(at_once(&two, Some("toolu_run")), why);
    two.chat.set_session_id("second");
    assert_eq!(at_once(&two, Some("toolu_run")), why);

    // A yes is for every sub-agent.
    two.chat.elsewhere().prompted();
    two.allow();
    let answered = two.wait_in(&to, "later", Some("toolu_run"));
    assert!(answered.recv().unwrap().is_ok());
}

/// A no to a workflow run is dropped once the run has ended, so that a later one whose call has the
/// same ID asks for itself. Those of the runs that go on stay, and so does one outside a run.
#[test]
fn a_no_to_a_run_is_dropped_as_the_run_ends() {
    let two = two(true);
    let to = two.to("away::far");
    let (ends, goes_on) = (Some("toolu_run"), Some("toolu_other"));
    for run in [None, ends, goes_on] {
        let waiting = two.wait_in(&to, "first", run);
        two.chat.answer_elsewhere(&two.asked(), false);
        refusal(waiting.recv().unwrap());
    }
    two.chat.elsewhere().keep_runs(|call| Some(call) == goes_on);
    for run in [None, goes_on] {
        let answered = two.wait_in(&to, "later", run);
        refusal(answered.recv_timeout(Duration::from_secs(5)).unwrap());
    }
    let asks = two.wait_in(&to, "again", ends);
    two.chat.answer_elsewhere(&two.asked(), true);
    assert!(asks.recv().unwrap().is_ok());
}

/// A question tells which workflow runs wait for its answer, each once, whoever led to it, and
/// not one whose agents were stopped.
#[test]
fn a_question_tells_the_workflow_runs_that_wait_for_it() {
    let two = two(true);
    let to = two.to("away::far");
    let mut waiting = Vec::new();
    for run in [
        None,
        Some("toolu_run"),
        Some("toolu_run"),
        Some("toolu_other"),
    ] {
        waiting.push(two.wait_in(&to, "waits", run));
        two.asked();
    }
    let elsewhere = two.chat.elsewhere();
    let id = two.asked().id;
    let gone = Leaving {
        run: Some("toolu_gone".into()),
        ..Leaving::default()
    };
    let stopped = elsewhere.reach(&to, gone, Mode::Default, &|| true);
    assert_eq!(stopped.err(), Some(Denial::Stopped));
    let until = Instant::now() + Duration::from_secs(5);
    let mut runs = elsewhere.waiting_runs(id);
    while runs.len() < 2 && Instant::now() < until {
        thread::sleep(Duration::from_millis(5));
        runs = elsewhere.waiting_runs(id);
    }
    runs.sort();
    assert_eq!(runs, ["toolu_other", "toolu_run"]);
    two.chat.answer_elsewhere(&two.asked(), false);
    assert_eq!(elsewhere.waiting_runs(id), Vec::<String>::new());
}

/// Without a person at the client nobody is asked, and dontAsk asks nobody: both refuse in the
/// words of before.
#[test]
fn nobody_is_asked_without_a_person_or_in_dont_ask() {
    for (person, mode) in [(false, Mode::BypassPermissions), (true, Mode::DontAsk)] {
        let two = two(person);
        let to = two.to("away::far");
        let elsewhere = two.chat.elsewhere();
        let result = elsewhere.reach(&to, Leaving::default(), mode, NEVER);
        assert_eq!(refusal(result), "UNANSWERED away::far");
        assert_eq!(elsewhere.question(), None);
    }
}

/// A sub-agent stopped while it waits takes its question with it.
#[test]
fn a_stopped_sub_agent_withdraws_its_question() {
    let two = two(true);
    let to = two.to("away::far");
    let elsewhere = two.chat.elsewhere();
    let result = elsewhere.reach(&to, Leaving::default(), Mode::Default, &|| true);
    assert_eq!(result.err(), Some(Denial::Stopped));
    assert_eq!(elsewhere.question(), None);
}

type End = fn(&mut Chat);

/// What ends a yes for `away`.
const ENDS: [(&str, End); 3] = [
    ("session", |chat| chat.set_session_id("second")),
    ("logout", |chat| chat.logout("away").unwrap()),
    ("account", |chat| {
        let key = Credential::api_key("another-key");
        chat.select_account("away", "work", key).unwrap();
    }),
];

/// Another Session, a logout of the Provider and another account of it each end the yes: what
/// still runs there sends nothing more, and the next sub-agent asks again.
#[test]
fn another_session_a_logout_and_another_account_end_the_yes() {
    for (what, end) in ENDS {
        let mut two = two(true);
        two.allow();
        let agent = two.agent("a1", "away::far");
        two.go(&agent);
        send(&two.outgoing, &agent, task("ONE")).unwrap();
        end(&mut two.chat);
        let refused = send(&two.outgoing, &agent, task("TWO")).unwrap_err();
        let TurnError::Failed(why) = refused else {
            panic!("{what}: {refused:?}");
        };
        assert!(why.contains("Away") && why.contains("not sent"), "{why}");
        assert_eq!(two.away.requests().len(), 1, "{what}");
        assert!(two.home.requests().is_empty(), "{what}");

        two.models = two.chat.agent_models(&two.outgoing, wording, true);
        match (two.models)("away::far") {
            // Without access it is refused as before, naming the Provider.
            Err(why) => assert!(what == "logout" && why.contains("away"), "{why}"),
            Ok(picked) => {
                let waiting = two.wait(&picked.to.unwrap(), "again");
                two.chat.answer_elsewhere(&two.asked(), false);
                refusal(waiting.recv().unwrap());
            }
        }
    }
}

/// What a sub-agent there started itself has no route of its own and sends nothing more either
/// once the yes ended: neither the ones that run, on a Model named or not, with their page and
/// summary requests, nor a new one, nor one of theirs.
#[test]
fn what_a_sub_agent_there_started_sends_nothing_after_the_yes_ended() {
    for (what, end) in ENDS {
        let mut two = two(true);
        two.allow();
        let agent = two.agent("a1", "away::far");
        two.go(&agent);
        let own = two.outgoing.for_agent(&agent);
        let models = (two.chat.elsewhere().models_on(&agent.home().unwrap())).unwrap();
        let unnamed = AgentTurn::new("a2".into());
        let named = AgentTurn::chosen("a3".into(), Some(models("haiku").unwrap().id), None);
        let deeper = own.for_agent(&named);
        let asks = |new: &str| {
            let request = |text: &str| Request {
                model: String::new(),
                messages: task(text),
                tools: Vec::new(),
                context: Arc::default(),
            };
            let interrupt = Interrupt::default();
            let bounds = Bounds {
                effort: "low",
                max_output: 100,
                attempts: 1,
            };
            [
                send(&own, &unnamed, task("UNNAMED")),
                send(&own, &named, task("NAMED")),
                send(&own, &AgentTurn::new(new.into()), task("NEW")),
                send(
                    &deeper,
                    &AgentTurn::new(format!("{new}-deeper")),
                    task("DEEPER"),
                ),
                (own.isolated(request("PAGE"), None, &mut |_| {}, &interrupt)).map(drop),
                (own.brief(
                    request("SUMMARY"),
                    None,
                    &named,
                    bounds,
                    &mut |_| {},
                    &interrupt,
                ))
                .map(drop),
            ]
        };
        assert!(asks("a4").iter().all(Result::is_ok), "{what}");
        assert_eq!(two.away.requests().len(), 6, "{what}");
        end(&mut two.chat);
        for refused in asks("a5") {
            let Err(TurnError::Failed(why)) = refused else {
                panic!("{what}: {refused:?}");
            };
            assert!(why.contains("Away") && why.contains("not sent"), "{why}");
        }
        assert_eq!(two.away.requests().len(), 6, "{what}");
        assert!(two.home.requests().is_empty(), "{what}");
    }
}

/// The end of a yes also ends a request there that is under way: whatever its reply asks for, a
/// wait before it goes again, a follow-up or the same without a picture, no other one goes, and
/// the sub-agent ends at once in the same words. Asked of a real adapter, as each sends its own.
#[test]
fn a_request_there_is_not_sent_again_after_the_yes_ended() {
    const LIMITED: &str = "429 Too Many Requests\r\nRetry-After: 8";
    let empty =
        json!({"choices": [{"index": 0, "delta": {"content": ""}, "finish_reason": "stop"}]});
    let picture = json!({"error": {"type": "invalid_request_error", "message":
        "messages.0.content.1.image.source.base64.data: At least one of the image dimensions \
         exceed max allowed size for many-image requests: 2000 pixels"}});
    let replies = [
        ("waiting", LIMITED, "{}".to_owned()),
        ("limited", LIMITED, "{}".to_owned()),
        (
            "empty",
            "200 OK",
            format!("data: {empty}\n\ndata: [DONE]\n\n"),
        ),
        ("picture", "400 Bad Request", picture.to_string()),
    ];
    for (what, status, body) in replies {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let (got, arrived) = mpsc::channel();
        let (answer, answers) = mpsc::channel::<()>();
        thread::spawn(move || {
            for socket in listener.incoming() {
                let mut reader = BufReader::new(socket.unwrap());
                let mut length = 0;
                let mut line = String::new();
                while line != "\r\n" {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if let Some(count) = line.strip_prefix("Content-Length: ") {
                        length = count.trim().parse().unwrap();
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                let _ = got.send(());
                let _ = answers.recv();
                let length = body.len();
                let reply = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\n\r\n{body}");
                let _ = reader.get_mut().write_all(reply.as_bytes());
            }
        });
        let home = Recording::new("home", "Home", &["main"], Some("main")).shared();
        let away = OpenAi::new(|name| (name == "OPENAI_BASE_URL").then(|| base.clone()));
        let store = (Memory::default().with("home", Credential::api_key(HOME_KEY)))
            .with("openai", Credential::api_key(AWAY_KEY));
        let mut chat = Chat::new(vec![home.clone(), Arc::new(away)], Box::new(store));
        chat.set_session_id("first");
        chat.login("home").unwrap();
        chat.login("openai").unwrap();
        let outgoing = Arc::new(chat.submit("MAIN PROMPT").unwrap());
        let models = chat.agent_models(&outgoing, wording, true);
        let mut two = Two {
            chat,
            away: home.clone(),
            home,
            outgoing,
            models,
        };
        let agent = two.agent("a1", "openai::far");
        let waiting = two.wait(agent.to().unwrap(), "first");
        two.chat.answer_elsewhere(&two.asked(), true);
        agent.go(waiting.recv().unwrap().ok().unwrap());

        let picture = Content::Image(crate::domain::action::Image {
            media_type: "image/png".into(),
            data: "AAAA".into(),
        });
        let (outgoing, sent) = (two.outgoing.clone(), agent.clone());
        let (told, retries) = mpsc::channel();
        let (over, refused) = mpsc::channel();
        thread::spawn(move || {
            let request = Request {
                model: String::new(),
                messages: vec![Message::UserBlocks(vec![picture])],
                tools: Vec::new(),
                context: Arc::default(),
            };
            let mut event = |event| {
                if let Event::Retry(_) = event {
                    let _ = told.send(());
                }
            };
            let interrupt = Interrupt::default();
            let _ = over.send(outgoing.isolated(request, Some(&sent), &mut event, &interrupt));
        });
        arrived.recv_timeout(Duration::from_secs(10)).unwrap();
        if what == "waiting" {
            answer.send(()).unwrap();
            retries.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        two.chat.logout("openai").unwrap();
        let _ = answer.send(());
        let refused = refused.recv_timeout(Duration::from_secs(4));
        let refused = refused.expect(what).unwrap_err();
        let after = send(&two.outgoing, &agent, task("AFTER")).unwrap_err();
        assert_eq!(refused, after, "{what}");
        assert!(format!("{refused:?}").contains("not sent"), "{refused:?}");
        assert!(arrived.try_recv().is_err(), "{what}");
    }
}

/// Without access to a Provider nothing is asked about it, however often a workflow that goes on
/// after its logout comes back: each agent is refused at once with how to log in again, and so is
/// one that waited for the answer at the logout. After a login it is asked about again.
#[test]
fn nothing_is_asked_about_a_provider_without_access() {
    let mut two = two(true);
    let to = two.to("away::far");
    let run = Some("toolu_run");
    let waits = two.wait_in(&to, "waits", run);
    two.asked();
    two.chat.logout("away").unwrap();
    let mut told = vec![refusal(waits.recv().unwrap())];
    for _ in 0..3 {
        let answered = two.wait_in(&to, "later", run);
        let answered = answered.recv_timeout(Duration::from_secs(5));
        told.push(refusal(answered.unwrap()));
        assert_eq!(two.chat.elsewhere().question(), None);
    }
    for why in told {
        assert!(why.starts_with("UNRESOLVED NotConnected"), "{why}");
        assert!(why.contains("far") && why.contains("away"), "{why}");
    }
    // The conversation's own Provider is no other once its key is gone.
    let home = (two.chat.elsewhere().models_on(&to.model).unwrap())("home::main");
    two.chat.logout("home").unwrap();
    let answered = two.wait_in(&home.unwrap().to.unwrap(), "back", run);
    let why = refusal(answered.recv().unwrap());
    assert!(why.starts_with("UNRESOLVED NotConnected"), "{why}");

    two.chat
        .store
        .save("home", &Credential::api_key(HOME_KEY))
        .unwrap();
    two.chat
        .store
        .save("away", &Credential::api_key(AWAY_KEY))
        .unwrap();
    two.chat.login("home").unwrap();
    two.chat.login("away").unwrap();
    two.models = two.chat.agent_models(&two.outgoing, wording, true);
    two.allow();
}

/// A yes that opens no way there, for the key is gone meanwhile, is not told as the user's no but
/// with how to log in, and asks no more.
#[test]
fn a_yes_without_access_is_not_told_as_a_no() {
    let mut two = two(true);
    let to = two.to("away::far");
    let waiting = two.wait(&to, "first");
    let asked = two.asked();
    two.chat.store.remove("away").unwrap();
    two.chat.answer_elsewhere(&asked, true);
    let why = refusal(waiting.recv().unwrap());
    assert!(why.starts_with("UNRESOLVED NotConnected"), "{why}");
    let answered = two.wait(&to, "later").recv_timeout(Duration::from_secs(5));
    assert_eq!(refusal(answered.unwrap()), why);
}

/// What a sub-agent starts within a call of its own goes its way too, whatever the Outgoing it is
/// sent on goes to, with its page requests and what that one starts: to the other Provider, told
/// with it, until the yes ends, or back to the conversation's own.
#[test]
fn what_runs_within_a_sub_agents_call_goes_its_way() {
    let mut two = two(true);
    two.allow();
    let away = two.agent("a1", "away::far");
    two.go(&away);
    let nested = AgentTurn::new("a2".into()).within(Some(away.clone()));
    let deeper = AgentTurn::new("a3".into()).within(Some(nested.clone()));
    for agent in [&nested, &nested.helper().unwrap(), &deeper] {
        send(&two.outgoing, agent, task("WITHIN")).unwrap();
    }
    assert_eq!(two.away.requests().len(), 3);
    assert!(two.home.requests().is_empty());
    let route = two.outgoing.agent_route(&nested);
    assert_eq!(two.outgoing.told(&route), "away::far");
    assert_eq!(nested.home().unwrap().provider, "away");
    let own = two.outgoing.for_agent(&nested);
    assert_eq!((own.recipient(), own.model().id.as_str()), ("away", "far"));

    let models = (two.chat.elsewhere().models_on(&away.home().unwrap())).unwrap();
    let picked = models("home::main").unwrap();
    let back = AgentTurn::chosen("a4".into(), Some(picked.id), None).toward(picked.to);
    two.go(&back);
    let nested_back = AgentTurn::new("a5".into()).within(Some(back));
    send(&own, &nested_back, task("BACK")).unwrap();
    assert_eq!(two.home.requests().len(), 1);

    two.chat.logout("away").unwrap();
    let refused = send(&two.outgoing, &deeper, task("AFTER")).unwrap_err();
    assert!(format!("{refused:?}").contains("not sent"), "{refused:?}");
    assert_eq!(two.away.requests().len(), 3);
}

/// What goes on into the next Session, as a workflow does through /clear, asks there again.
#[test]
fn a_workflow_that_outlives_its_session_asks_again() {
    let mut two = two(true);
    two.allow();
    let to = two.to("away::far");
    two.chat.set_session_id("second");
    let waiting = two.wait(&to, "outlives");
    two.chat.answer_elsewhere(&two.asked(), false);
    refusal(waiting.recv().unwrap());
}

/// The same Session's ID given again ends nothing.
#[test]
fn the_same_session_keeps_the_yes() {
    let mut two = two(true);
    two.allow();
    two.chat.set_session_id("first");
    let agent = two.agent("a1", "away::far");
    two.go(&agent);
}

/// A sub-agent of a sub-agent on the other Provider resolves its Models there: a family is that
/// Provider's, and a Model of the conversation's Provider goes back to that one without a
/// question.
#[test]
fn a_sub_agents_own_sub_agents_are_judged_on_its_provider() {
    let two = two(true);
    two.allow();
    let agent = two.agent("a1", "away::far");
    two.go(&agent);
    let elsewhere = two.chat.elsewhere();
    let models = elsewhere.models_on(&agent.home().unwrap()).unwrap();
    assert_eq!(models("haiku"), Ok(Picked::from("far-haiku".to_owned())));
    assert_eq!(models("opus"), Ok(Picked::from("far".to_owned())));
    let back = models("home::main").unwrap();
    let nested = AgentTurn::chosen("a2".into(), Some(back.id), None).toward(back.to);
    two.go(&nested);
    let own = two.outgoing.for_agent(&agent);
    send(&own, &nested, task("NESTED")).unwrap();
    assert_eq!(two.home.keys(), [HOME_KEY]);
    assert!(two.away.requests().is_empty());
}

/// A sub-agent on another Provider is told with it in a Combo too, and so is what it starts itself.
/// On a target of the Combo, whichever answers, it is told by its Model alone, as the user chose
/// those for the conversation.
#[test]
fn a_combos_sub_agent_is_told_with_a_provider_that_is_no_target() {
    let settings = json!({"combos": {"team": {"strategy": "priority", "targets": [
        {"provider": "home", "model": "main"}, {"provider": "other", "model": "third"}]}}});
    let combo = (crate::application::combo::parse_combos(&settings).unwrap()).remove("team");
    let two = two_with(true, |chat| {
        let keys = [HOME_KEY, "test-other-key"].map(Credential::api_key);
        chat.select_combo(combo.unwrap(), keys.to_vec()).unwrap();
    });
    let on = |provider: &str, id: &str| AgentRoute {
        model: ModelRef {
            provider: provider.into(),
            id: id.into(),
        },
        effort: None,
    };
    assert_eq!(two.outgoing.told(&on("home", "main")), "main");
    assert_eq!(two.outgoing.told(&on("other", "third")), "third");

    two.allow();
    let agent = two.agent("a1", "away::far");
    two.go(&agent);
    assert_eq!(
        two.outgoing.told(&two.outgoing.agent_route(&agent)),
        "away::far"
    );
    let own = two.outgoing.for_agent(&agent);
    let nested = AgentTurn::new("a2".into());
    assert_eq!(own.told(&own.agent_route(&nested)), "away::far");
}

/// Puts `chat`, whose Session is empty, on a Combo of both Providers.
fn on_both(chat: &mut Chat) {
    on_combo(chat, [("home", "main"), ("away", "far")]);
}

/// As [`on_both`], on a Combo of the Models `targets`.
fn on_combo(chat: &mut Chat, targets: [(&str, &str); 2]) {
    let targets = targets.map(|(provider, model)| json!({"provider": provider, "model": model}));
    let settings = json!({"combos": {"team": {"strategy": "priority", "targets": targets}}});
    let mut combos = crate::application::combo::parse_combos(&settings).unwrap();
    let keys = [HOME_KEY, AWAY_KEY].map(Credential::api_key);
    chat.select_combo(combos.remove("team").unwrap(), keys.to_vec())
        .unwrap();
}

/// An emptied conversation begins elsewhere on a Provider that it did not have in its last Turn, a
/// Combo's second target too. One that the person let go to another Provider goes on.
#[test]
fn an_emptied_conversation_begins_elsewhere_on_a_provider_it_did_not_have() {
    let Two {
        mut chat, outgoing, ..
    } = two(false);
    let mut had = None;
    assert!(!outgoing.begins_elsewhere(&mut had));
    let mut next = |ready: &dyn Fn(&mut Chat)| {
        chat.finish("An answer.");
        ready(&mut chat);
        chat.submit("NEXT").unwrap().begins_elsewhere(&mut had)
    };
    let emptied = |chat: &mut Chat| chat.restore(Vec::new());
    assert!(!next(&|chat| {
        chat.choose("away::far").unwrap();
        chat.confirm().unwrap();
    }));
    assert!(!next(&emptied));
    assert!(next(&|chat| {
        emptied(chat);
        chat.choose("home::main").unwrap();
    }));
    assert!(next(&|chat| {
        emptied(chat);
        on_both(chat);
    }));
    assert!(!next(&emptied));
}

/// The observers of a sub-agent go along with the conversation to a Provider that it had as that one
/// started, a Combo's other target too, and to no other.
#[test]
fn a_sub_agents_observers_go_to_no_provider_that_came_since() {
    let plain = two(true);
    let team = two_with(true, on_both);
    let third = Recording::new("third", "Third", &["third"], None).shared();
    for (two, goes) in [(&plain, false), (&team, true)] {
        let on = |provider: &Arc<Recording>, model: &str| {
            let key = Credential::api_key(HOME_KEY);
            Arc::new(two.outgoing.beside((provider.clone(), key, model.into())))
        };
        let started = on(&two.home, "main");
        let watching = |now: Arc<Outgoing>| started.watching(now).model().qualified();
        assert_eq!(watching(on(&two.home, "small-haiku")), "home::small-haiku");
        let away = if goes { "away::far" } else { "home::main" };
        assert_eq!(watching(on(&two.away, "far")), away);
        assert_eq!(watching(on(&third, "third")), "home::main");
    }
}

/// A Combo takes along the sub-agents of the conversation it was chosen for, and none from before
/// that one was emptied: such a one goes back to the Provider it ran on, however often it is
/// resumed, and that Provider is asked about unless it is a target.
#[test]
fn a_combo_takes_along_only_the_sub_agents_of_its_conversation() {
    let before = AgentTurn::new("a1".into());
    two(true).outgoing.start_agent(&before);
    let team = two_with(true, on_both);
    // What a Turn starts its sub-agents on once a target answered it.
    let answered = |by: &Arc<Recording>, model: &str| {
        let mut key = Credential::api_key(HOME_KEY);
        key.combo = true;
        team.outgoing.beside((by.clone(), key, model.into()))
    };
    let within = AgentTurn::new("a2".into());
    answered(&team.home, "main").start_agent(&within);
    let now = answered(&team.away, "far");
    for _ in 0..2 {
        let goes = |agent: &AgentTurn| now.start_agent(&agent.fresh()).model.qualified();
        assert_eq!(goes(&before), "home::main");
        assert_eq!(goes(&within), "away::far");
    }

    let other = two_with(true, |chat| {
        on_combo(chat, [("away", "far"), ("other", "third")])
    });
    for (two, agent, asks) in [
        (&team, &before, None),
        (&team, &within, None),
        (&other, &before, Some("home::main".to_owned())),
        (&other, &within, None),
    ] {
        let to = two.chat.elsewhere().returning(agent);
        assert_eq!(to.map(|to| to.model.qualified()), asks);
    }
}

/// What a sub-agent has said so far goes back to the Provider it ran on and to no other, although
/// the conversation is on another one by now: that one is then asked about.
#[test]
fn a_resumed_sub_agent_goes_back_to_the_provider_it_ran_on() {
    let mut two = two(true);
    let agent = AgentTurn::new("a1".into());
    send(&two.outgoing, &agent, task("ONE")).unwrap();
    assert_eq!(two.chat.elsewhere().returning(&agent), None);

    two.chat.finish("An answer.");
    two.chat.choose("away::far").unwrap();
    two.chat.confirm().unwrap();
    two.outgoing = Arc::new(two.chat.submit("NEXT").unwrap());
    two.models = two.chat.agent_models(&two.outgoing, wording, true);
    let to = two.chat.elsewhere().returning(&agent).unwrap();
    assert_eq!(to.model.qualified(), "home::main");
    // Whatever launches it, it does not go to the conversation's Provider of now.
    let resumed = agent.fresh();
    send(&two.outgoing, &resumed, task("TWO")).unwrap();
    assert_eq!(two.home.requests().len(), 2);
    assert!(two.away.requests().is_empty());

    let waiting = two.wait(&to, "a1");
    two.chat.answer_elsewhere(&two.asked(), true);
    let route = waiting.recv().unwrap().ok().unwrap();
    send(&two.outgoing, &resumed.again_on(route), task("THREE")).unwrap();
    assert_eq!(two.home.requests().len(), 3);
}
