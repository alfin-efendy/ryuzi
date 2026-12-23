//! What a background Session asks after its Turn (ticket f12-background-and-delegated-work/21):
//! where it stands, for its job, and a name, on the Provider of its Model (ADR 0007), at seam AS4
//! against tests/fixtures/background/bg-classifier-piped.json. The request texts are Ryuzi's own
//! (ADR 0025), so their facts are compared, and Ryuzi sends no `x-app` header (ADR 0037).

use super::attach::{rows_of, s, utf8, Bench};
use super::*;
use common::shell;

const CLASSIFIER: &str =
    include_str!("../../../../tests/fixtures/background/bg-classifier-piped.json");
const ATTACH: &str = include_str!("../../../../tests/fixtures/background/attach-120x40.json");
const PERMISSION: &str =
    include_str!("../../../../tests/fixtures/background/bg-worktree-permission.json");
const LISTING: &str = include_str!("../../../../tests/fixtures/background/agents-list-piped.json");
/// The recordings' helper Model.
const HELPER: &str = "claude-haiku-5-5";
const PROMPT: &str = "Say hello.";
const REPLY: &str = "Hello from the mock.";
/// The recording's mock: the Turn gets the reply, and every other request a label that is no JSON.
const CONTROL: [&str; 6] = [
    "--target-model",
    MAIN_MODEL,
    "--reply",
    "c12 probe greeting",
    "--respond",
    "reply:Hello from the mock.",
];

fn case(name: &str) -> Value {
    recorded(CLASSIFIER)["expected"][name].take()
}

/// The entry of a running Session as agents-list-piped.json records it at `when`.
fn running(when: &str) -> Value {
    recorded(LISTING)["expected"]["running"][when].take()
}

/// A mock that answers the Turn with [`REPLY`] and the helper's requests with `replies` in turn.
fn helper_replies(replies: &[String]) -> Vec<String> {
    let mut args: Vec<String> = ["--target-model", HELPER, "--reply", REPLY]
        .map(str::to_owned)
        .into();
    for reply in replies {
        args.extend(["--respond".to_owned(), format!("reply:{reply}")]);
    }
    args
}

/// A background Session in a profile of its own.
struct Reporting {
    bench: Bench,
    extra: Vec<(&'static str, String)>,
    short: String,
    service: (u32, u64),
}

impl Reporting {
    /// `--bg` with `prompt` in a profile whose user settings are `settings`, with `variables` and
    /// the mock of `args`.
    fn start(
        args: &[String],
        variables: &[(&'static str, &str)],
        settings: Option<&Value>,
        prompt: Option<&str>,
    ) -> Reporting {
        Reporting::start_with(|_| args.to_vec(), variables, settings, prompt)
    }

    /// As `start`, with the mock of what `args` gives for the folder it may write scripts to.
    fn start_with(
        args: impl FnOnce(&Path) -> Vec<String>,
        variables: &[(&'static str, &str)],
        settings: Option<&Value>,
        prompt: Option<&str>,
    ) -> Reporting {
        let mut bench = Bench::with(|_, folder| args(folder));
        if let Some(settings) = settings {
            bench.term.write_settings(&settings.to_string());
        }
        let mut extra = bench.extra();
        extra.extend(
            variables
                .iter()
                .map(|(name, value)| (*name, (*value).to_owned())),
        );
        let argv: Vec<&str> = ["--bg"].into_iter().chain(prompt).collect();
        let run = bench.term.run_piped_with(&argv, &bench.workspace, &extra);
        bench.owned.record();
        assert_eq!(run.status.code(), Some(0), "{}", utf8(&run.stderr));
        let short = short_of(&utf8(&run.stdout));
        let lock = fs::read_to_string(bench.term.profile.join("daemon.lock")).unwrap();
        let lock: Value = serde_json::from_str(&lock).unwrap();
        let service = (number(&lock["pid"]) as u32, number(&lock["procStartFt"]));
        Reporting {
            bench,
            extra,
            short,
            service,
        }
    }

    /// The bodies of the requests the mock has, in order, none with an `x-app` header.
    fn requests(&self) -> Vec<Value> {
        (self.bench.mock.log().iter())
            .filter(|record| record["type"].str() == "request")
            .map(|record| {
                let headers = record["headers"].to_text().to_lowercase();
                assert!(!headers.contains("x-app"), "{headers}");
                serde_json::from_str(record["bodyUtf8"].str()).unwrap()
            })
            .collect()
    }

    /// Waits for `count` requests and returns them, the Turn's after the title's when they raced.
    fn asked(&self, count: usize) -> Vec<Value> {
        let mut requests = wait_for(Duration::from_secs(60), "the requests", || {
            let requests = self.requests();
            (requests.len() >= count).then_some(requests)
        });
        if requests[0]["model"] == MAIN_MODEL {
            requests.swap(0, 1);
        }
        requests
    }

    fn job(&self) -> Value {
        self.bench.job(&self.short)
    }

    /// Waits until the job holds `value` under `key`, and the Session is idle again.
    fn settles(&mut self, key: &str, value: &str) {
        let short = self.short.clone();
        wait_for(Duration::from_secs(60), value, || {
            (self.job()[key] == value).then_some(())
        });
        self.bench.status(&short, "idle");
    }

    /// The Session as `agents --json` lists it, with the ended ones too when `all`: the members the
    /// recording keeps.
    fn listed(&self, all: bool) -> Value {
        let mut argv = vec!["agents", "--json"];
        if all {
            argv.push("--all");
        }
        let run = (self.bench.term).run_piped_with(&argv, &self.bench.workspace, &self.extra);
        assert_eq!(run.status.code(), Some(0), "{}", utf8(&run.stderr));
        let entries: Vec<Value> = serde_json::from_slice(&run.stdout).unwrap();
        (entries.into_iter())
            .map(|entry| {
                let kept = ["kind", "name", "status", "state"]
                    .iter()
                    .filter_map(|key| Some(((*key).to_owned(), entry.get(*key)?.clone())));
                Value::Object(kept.collect())
            })
            .collect()
    }

    /// Stops the Session, whose service then exits, and ends what the profile records.
    fn stop(self) {
        let argv = ["stop", &self.short];
        let run = (self.bench.term).run_piped_with(&argv, &self.bench.workspace, &self.extra);
        assert_eq!(utf8(&run.stdout), format!("stopped {}\n", self.short));
        assert!(
            processes::ends_within(self.service.0, self.service.1, Duration::from_secs(60)),
            "the service still runs"
        );
        self.bench.owned.end();
    }
}

/// The text of a request's one user message.
fn question(request: &Value) -> String {
    assert_eq!(
        request["messages"].as_array().unwrap().len(),
        1,
        "{request}"
    );
    last_user_text(request)
}

/// Compares the requests with the recorded ones: their Models, streaming, whether they offer
/// tools, and the facts each carries.
fn compare(requests: &[Value], recorded: &Value) {
    let shape = |request: &Value| {
        let tools = request["tools"].as_array().map_or(0, Vec::len);
        (
            request["model"].clone(),
            request["stream"] == true,
            tools > 0,
        )
    };
    let recorded = recorded.as_array().unwrap();
    let expected: Vec<_> = (recorded.iter())
        .map(|request| {
            let tools = request["tools"].as_u64().unwrap() > 0;
            (request["model"].clone(), request["stream"] == true, tools)
        })
        .collect();
    let given: Vec<_> = requests.iter().map(shape).collect();
    assert_eq!(given, expected, "{requests:#?}");
    let mut classification = String::new();
    for (request, recorded) in requests.iter().zip(recorded) {
        let kind = recorded["kind"].as_str().unwrap();
        if kind == "turn" {
            continue;
        }
        if kind == "title" {
            assert!(question(request).contains(PROMPT), "{request}");
            continue;
        }
        assert!(!request["system"].is_null(), "{kind}: {request}");
        let text = question(request);
        let facts: &[&str] = match kind {
            "label" => &[PROMPT, REPLY, "2 to 4", "lowercase"],
            _ => &[
                "working (for 0m)",
                "Tools used in this Turn: none",
                "\"Say hello.\"",
                "20 characters",
                REPLY,
            ],
        };
        for fact in facts {
            assert!(text.contains(fact), "{kind} lacks {fact:?}: {text}");
        }
        match kind {
            "classification" => classification = text,
            // The same question, asking for the object alone.
            "classificationRetry" => {
                assert!(text.starts_with(&classification), "{text}");
                let added = &text[classification.len()..];
                assert!(added.contains("JSON") && added.contains("alone"), "{added}");
            }
            _ => {}
        }
    }
}

/// AC3, `expected.control`: the title before the Turn, then the classification, again when its
/// reply is no JSON, then the label, which names the Session.
#[test]
fn a_session_is_classified_and_named_after_its_turn() {
    let recorded = case("control");
    let args = CONTROL.map(str::to_owned);
    let mut session = Reporting::start(
        &args,
        &[("ANTHROPIC_SMALL_FAST_MODEL", HELPER)],
        None,
        Some(PROMPT),
    );
    let name = running("afterTurn")["name"].take();
    session.settles("name", name.as_str().unwrap());
    compare(&session.asked(5), &recorded["requests"]);
    assert_eq!(session.listed(false), recorded["listedAfterTheLabel"]);
    // A classification that is no JSON leaves the reply's last line as the detail.
    let job = session.job();
    assert_eq!(
        (
            &job["state"],
            &job["tempo"],
            &job["detail"],
            &job["nameSource"]
        ),
        (
            &json!("working"),
            &json!("idle"),
            &json!(REPLY),
            &json!("auto")
        )
    );
    // The label is on the composer's rule and is the title, also of the Session a later attach
    // wakes (attach-120x40.json `launches[0].steps[1]` and `launches[2]`).
    let attach = super::recorded(ATTACH);
    let step = &attach["launches"][0]["steps"][1];
    let rule = s(&step["rows"]["36"]).replace("{rule99}", &"─".repeat(99));
    let title = s(&step["title"]).replace('✳', "▜");
    let short = session.short.clone();
    let shows = |session: &Reporting| {
        let steps = [
            shell::wait_for("named", &rule),
            shell::keys("detach", &["Ctrl+Z"]),
            shell::wait_exit("detached"),
        ];
        let capture = session.bench.launch(&["attach", &short], &steps);
        assert_eq!(capture.exit_code(), 0);
        let named = capture.screen("named");
        assert_eq!(shell::row(named, 36), rule);
        assert_eq!(named["title"].str(), title);
    };
    shows(&session);
    session.bench.piped(&["stop", &short]);
    assert_eq!(session.listed(true), recorded["listedAllAfterStop"]);
    session.bench.owned.record();
    shows(&session);
    session.bench.owned.record();
    session.stop();
}

/// `expected.blocked` and `done`: a classification that is JSON sets the job's state, a label is
/// cleaned, one that is conversation is not taken, and a job that is done stays done after `stop`.
#[test]
fn a_classification_sets_the_state_and_a_label_of_talk_is_not_taken() {
    for name in ["blocked", "done"] {
        let recorded = case(name);
        let classification = recorded["mockReplies"]["classification"].to_string();
        let label = recorded["mockReplies"]["label"].as_str().unwrap();
        let args = helper_replies(&[
            json!({"title": "Greeting"}).to_string(),
            classification,
            label.to_owned(),
        ]);
        let mut session = Reporting::start(
            &args,
            &[("ANTHROPIC_SMALL_FAST_MODEL", HELPER)],
            None,
            Some(PROMPT),
        );
        session.settles("state", name);
        compare(&session.asked(4), &recorded["requests"]);
        // The label's reply has been taken once its request was answered.
        thread::sleep(Duration::from_secs(1));
        assert_eq!(
            session.listed(false),
            recorded["listedAfterTheLabel"],
            "{name}"
        );
        let short = session.short.clone();
        session.bench.piped(&["stop", &short]);
        assert_eq!(
            session.listed(true),
            recorded["listedAllAfterStop"],
            "{name}"
        );
        let job = session.job();
        for (key, value) in recorded["jobAfterStop"].as_object().unwrap() {
            assert_eq!(&job[key], value, "{name}: {key} of {job}");
        }
        session.bench.owned.end();
    }
}

/// AC4, `expected.classifierVariable` and `classifierVariableInSettings`: the recording's second
/// Model variable, under Ryuzi's name, changes no request's Model, from the environment or from
/// the user settings.
#[test]
fn the_classifier_model_variable_changes_no_requests_model() {
    const NAME: &str = "RYUZI_BG_CLASSIFIER_MODEL";
    for (name, variables, settings) in [
        (
            "classifierVariable",
            &[(NAME, "claude-sonnet-4-6")][..],
            None,
        ),
        (
            "classifierVariableInSettings",
            &[],
            Some(json!({"env": {NAME: "claude-sonnet-4-6"}})),
        ),
    ] {
        let recorded = case(name);
        let mut variables = variables.to_vec();
        variables.push(("ANTHROPIC_SMALL_FAST_MODEL", HELPER));
        let args = CONTROL.map(str::to_owned);
        let mut session = Reporting::start(&args, &variables, settings.as_ref(), Some(PROMPT));
        session.settles("name", "c12 probe greeting");
        let models = |requests: &[Value]| -> Vec<Value> {
            (requests.iter())
                .map(|request| request["model"].clone())
                .collect()
        };
        let expected = models(recorded["requests"].as_array().unwrap());
        assert_eq!(models(&session.asked(5)), expected, "{name}");
        session.stop();
    }
}

/// AC5: Anthropic without a helper Model is asked nothing but the Turn (ADR 0007), so the Session
/// keeps the prompt as its name; one without a prompt asks nothing at all.
#[test]
fn without_a_helper_model_or_a_prompt_nothing_else_is_asked() {
    let args = CONTROL.map(str::to_owned);
    let mut session = Reporting::start(&args, &[], None, Some(PROMPT));
    let short = session.short.clone();
    session.bench.status(&short, "idle");
    // A request after the Turn would have been sent as it ended.
    thread::sleep(Duration::from_secs(2));
    let requests = session.requests();
    assert_eq!(requests.len(), 1, "{requests:#?}");
    assert_eq!(requests[0]["model"], MAIN_MODEL);
    // Named as during the Turn, and listed as after one otherwise.
    let listed = &session.listed(false)[0];
    let (during, after) = (running("duringTurn"), running("afterTurn"));
    assert_eq!(listed["name"], during["name"], "{listed}");
    for key in ["kind", "status", "state"] {
        assert_eq!(listed[key], after[key], "{key} of {listed}");
    }
    assert!(session.job()["name"].is_null());
    session.stop();

    let helper = [("ANTHROPIC_SMALL_FAST_MODEL", HELPER)];
    let mut idle = Reporting::start(&args, &helper, None, None);
    let short = idle.short.clone();
    idle.bench.status(&short, "idle");
    thread::sleep(Duration::from_secs(2));
    let requests = idle.requests();
    assert!(requests.is_empty(), "{requests:#?}");
    idle.stop();
}

/// Types `line` into the Session's terminal and enters it.
fn enter(session: &Reporting, line: &str) {
    for input in [line, "\r"] {
        let request = json!({"op": "terminal", "short": session.short, "input": input});
        assert_eq!(session.bench.control(request)["ok"], true, "{line}");
        thread::sleep(Duration::from_millis(500));
    }
}

/// The name the label gave stands under a later Turn's permission prompt, whose rows it moves up
/// by one (bg-worktree-permission.json `expected.attach.steps[0].rows`, whose Session was named
/// during its first Turn).
#[test]
fn the_label_stands_under_a_permission_prompt() {
    let fixture = super::recorded(PERMISSION);
    let rows = &fixture["expected"]["attach"]["steps"][0]["rows"];
    let args = |folder: &Path| {
        let input = json!({"command": "mkdir marker", "description": "Create a marker directory"});
        let scripts = [
            common::mock::text_script("msg_hello", REPLY),
            common::mock::tool_use_script("msg_ask", "toolu_ask", "Bash", &input.to_string()),
        ];
        let mut args = [
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "c12 probe greeting",
        ]
        .map(str::to_owned)
        .to_vec();
        for (index, script) in scripts.iter().enumerate() {
            let path = folder.join(format!("{index}.sse"));
            fs::write(&path, script).unwrap();
            args.extend(["--queue-events".into(), path.to_str().unwrap().into()]);
        }
        args
    };
    let helper = [("ANTHROPIC_SMALL_FAST_MODEL", HELPER)];
    let mut session = Reporting::start_with(args, &helper, None, Some(PROMPT));
    session.settles("name", "c12 probe greeting");
    enter(&session, "Create the marker directory.");
    let short = session.short.clone();
    session.bench.status(&short, "waiting");
    let steps = [
        shell::wait_for("asked", "Do you want to proceed?"),
        shell::keys("detach", &["Ctrl+Z"]),
        shell::wait_exit("detached"),
    ];
    let capture = session.bench.launch(&["attach", &short], &steps);
    let asked = capture.screen("asked");
    let rule = "─".repeat(99);
    for index in ["36", "38", "39"] {
        assert_eq!(
            shell::row(asked, index.parse().unwrap()),
            s(&rows[index])
                .replace("{rule99}", &rule)
                .replace("4. No", "3. No"),
            "row {index}
{}",
            rows_of(asked)
        );
    }
    session.stop();
}

/// The job stays its Session's after `/clear` gave the conversation another id
/// (chunk-tg43g3rb.js `Qt`, which writes the job it was launched for; not recorded). The new
/// conversation does not show the label (chunk-6sn3r9zx.js `standaloneAgentContext`, which keeps
/// only a name the user gave).
#[test]
fn the_job_follows_its_session_after_clear() {
    let blocked =
        json!({"state": "blocked", "detail": "asks", "tempo": "blocked", "needs": "a word"});
    let args = helper_replies(&[
        json!({"title": "Greeting"}).to_string(),
        json!({"state": "done", "detail": "said hello", "tempo": "idle"}).to_string(),
        "greeting reply".to_owned(),
        json!({"title": "Another"}).to_string(),
        blocked.to_string(),
    ]);
    let helper = [("ANTHROPIC_SMALL_FAST_MODEL", HELPER)];
    let mut session = Reporting::start(&args, &helper, None, Some(PROMPT));
    session.settles("name", "greeting reply");
    assert_eq!(session.job()["state"], "done");
    enter(&session, "/clear");
    let steps = [
        shell::wait_for("cleared", "❯"),
        shell::keys("detach", &["Ctrl+Z"]),
        shell::wait_exit("detached"),
    ];
    let capture = session.bench.launch(&["attach", &session.short], &steps);
    let rows = rows_of(capture.screen("cleared"));
    assert!(rows.contains(&"─".repeat(120)), "{rows}");
    assert!(!rows.contains("greeting reply"), "{rows}");
    enter(&session, "Say hello once more.");
    session.settles("state", "blocked");
    assert_eq!(session.job()["needs"], "a word");
    session.stop();
}

/// A job whose Session said it is done works again with the next Turn, also when that Turn's
/// Provider may not be asked where it stands, as after a switch of the Model.
#[test]
fn a_done_job_works_again_without_a_helper_model() {
    let args = CONTROL.map(str::to_owned);
    let mut session = Reporting::start(&args, &[], None, Some(PROMPT));
    let short = session.short.clone();
    session.bench.status(&short, "idle");
    let mut job = session.job();
    job["state"] = "done".into();
    job["tempo"] = "idle".into();
    let path = (session.bench.term.profile).join(format!("jobs/{short}/state.json"));
    fs::write(path, job.to_string()).unwrap();
    enter(&session, "Say hello once more.");
    session.settles("state", "working");
    assert_eq!(session.requests().len(), 2);
    session.stop();
}
