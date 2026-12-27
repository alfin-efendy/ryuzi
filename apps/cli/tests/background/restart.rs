//! The service restarts a crashed worker under the same Session id (ticket
//! f12-background-and-delegated-work/64, R40), at seam AS4: a temporary profile and Workspace, the
//! piped `--bg` launch, processes of that profile ended from outside, and what `agents --json`, the
//! job, the roster, the journal and the mock Provider then show, against
//! tests/fixtures/background/agents-list-piped.json (`expected.exitedOnItsOwn` and
//! `expected.afterRestart`) and worker-second-crash-piped.json (run 3).
//!
//! The recording names a Session by its label. All but the last test configure no helper Model, so
//! Ryuzi asks for no label and no state (ADR 0007) and the Session keeps its prompt as its name;
//! what is compared is that a restart sends nothing.
//!
//! The crash notices, the attached Client that stays and the rules that give a worker up are read
//! from the reference's source (chunk-dmyq58fg.js), not measured; the notices' words are
//! logs-piped.json `expected.afterSessionProcessDied` rows 46 and 48.

use super::attach::{crash, Bench};
use super::*;

const SECOND: &str =
    include_str!("../../../../tests/fixtures/background/worker-second-crash-piped.json");
/// The exit status the recorded terminations use; its low byte, 222, is what the service reports.
const CODE: u32 = 0xC0DE;
/// The reference waits ten seconds before it starts a crashed worker again (chunk-dmyq58fg.js
/// `kt`; agents-list-piped.json `expected.afterRestart.timeline`, 10.07 s).
const DELAY: Duration = Duration::from_secs(10);
/// How long after the delay a loaded machine may still take to show the replacement.
const SLACK: Duration = Duration::from_secs(30);

/// The job's state, detail and tempo.
pub(super) fn job_state(probe: &Probe, short: &str) -> Value {
    let job = probe.job(short);
    json!({"state": job["state"], "detail": job["detail"], "tempo": job["tempo"]})
}

/// Waits until the job of `short` reads as `state`.
fn job_becomes(probe: &Probe, short: &str, state: &Value) {
    wait_for(DELAY + SLACK, &format!("the job {state}"), || {
        (job_state(probe, short) == *state).then_some(())
    });
}

/// The registration of a Session process of `short` other than those of `seen`, once it is idle.
pub(super) fn idle_session(probe: &Probe, short: &str, seen: &[u64]) -> Value {
    wait_for(DELAY + SLACK, "an idle Session process", || {
        let entries = fs::read_dir(probe.profile.join("sessions")).ok()?;
        (entries.flatten())
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .find(|record| {
                record["jobId"] == short
                    && record["status"] == "idle"
                    && !seen.contains(&number(&record["pid"]))
            })
    })
}

/// The roster's worker of `short` once it is another process than `old`.
fn replacement(probe: &Probe, short: &str, old: (u32, u64)) -> (u32, u64) {
    wait_for(DELAY + SLACK, "a replacement worker", || {
        let text = fs::read_to_string(probe.profile.join("daemon/roster.json")).ok()?;
        let roster: Value = serde_json::from_str(&text).ok()?;
        let worker = &roster["workers"][short];
        let found = (
            worker["pid"].as_u64()? as u32,
            worker["procStart"].as_u64()?,
        );
        (found != old).then_some(found)
    })
}

/// Every request the mock has logged, whatever its Model.
pub(super) fn requests(mock: &MockProvider) -> usize {
    (mock.log().iter())
        .filter(|record| record["type"].str() == "request")
        .count()
}

/// The journal's user and assistant entries: each one's type and message content.
pub(super) fn conversation(probe: &Probe, session: &str) -> Vec<(String, Value)> {
    let journal = probe.journal(session).expect("the journal");
    (journal.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|entry| matches!(entry["type"].as_str(), Some("user" | "assistant")))
        .map(|entry| {
            (
                entry["type"].as_str().unwrap().to_owned(),
                entry["message"]["content"].clone(),
            )
        })
        .collect()
}

/// The recorded `entry` of a listing for the Session `short` of `session`, named `name`, with its
/// Session process's `record` once it has one.
fn listing(
    template: &Value,
    probe: &Probe,
    short: &str,
    name: &str,
    record: Option<&Value>,
) -> String {
    let job = probe.job(short);
    let mut values = vec![
        ("{short}", json!(short)),
        ("{ws}", json!(probe.workspace.to_string_lossy())),
        ("{jobCreatedMs}", job["createdAt"].clone()),
        ("{S}", job["sessionId"].clone()),
    ];
    if let Some(record) = record {
        values.push(("{newSessionPid}", record["pid"].clone()));
        values.push(("{newSessionStartMs}", record["startedAt"].clone()));
    }
    let mut entry = entry(template, &values);
    entry["name"] = name.into();
    printed(&[entry])
}

/// A launched Session with its prompt's Turn done: its short id, once its process is idle and its
/// reply `reply` is journaled.
pub(super) fn after_a_turn(
    probe: &Probe,
    mock: &MockProvider,
    owned: &mut Owned,
    prompt: &str,
    reply: &str,
) -> String {
    let launch = probe.bg(&["--bg", prompt], mock);
    owned.record();
    assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
    let short = short_of(&launch.stdout);
    idle_session(probe, &short, &[]);
    wait_for(Duration::from_secs(60), "the Turn's end", || {
        let journal = probe.journal(&session_of(probe, &short))?;
        journal.contains(reply).then_some(())
    });
    idle_session(probe, &short, &[]);
    owned.record();
    short
}

/// AC1 against agents-list-piped.json `expected.exitedOnItsOwn` and `expected.afterRestart`: the
/// recorded worker alone is ended after its Turn. The job stays, listed as working without a pid;
/// ten seconds later a worker with another pid and start time resumes the same Session, with no
/// request, and the job goes through `jobStates` in their order.
#[test]
fn a_terminated_worker_is_restarted_after_ten_seconds_with_the_same_id_and_no_request() {
    let fixture = recorded(AGENTS);
    let expected = &fixture["expected"];
    let restart = &expected["afterRestart"];
    let states = &restart["jobStates"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let session = session_of(&probe, &short);
    let first = idle_session(&probe, &short, &[]);
    let sent = requests(&mock);
    let turns = conversation(&probe, &session);
    let tree = Tree::record(&probe, &short, &mut owned);

    // The replacement is held before it runs, so that the job reads as resuming meanwhile.
    let hold = probe.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    let terminated = Instant::now();
    assert!(processes::end_with(tree.worker.0, tree.worker.1, CODE));
    job_becomes(&probe, &short, &states[0]["job"]);
    tree.gone();
    let until = listing(
        &restart["untilRestarted"]["entry"],
        &probe,
        &short,
        "Say hello.",
        None,
    );
    assert_eq!(
        until,
        listing(
            &expected["exitedOnItsOwn"]["withoutAll"],
            &probe,
            &short,
            "Say hello.",
            None
        )
    );
    for args in [&["agents", "--json"][..], &["agents", "--json", "--all"]] {
        probe.answers(args, &mock, &until);
    }

    let worker = replacement(&probe, &short, tree.worker);
    let waited = terminated.elapsed();
    assert!(
        (DELAY..DELAY + SLACK).contains(&waited),
        "replaced after {waited:?}"
    );
    owned.record();
    assert_ne!(worker.0, tree.worker.0);
    assert!(worker.1 > tree.worker.1, "the start time");
    let entry_of_worker = probe.read("daemon/roster.json")["workers"][&short].clone();
    assert_eq!(entry_of_worker["attempt"], 2);
    assert_eq!(entry_of_worker["sessionId"], session.as_str());
    job_becomes(&probe, &short, &states[1]["job"]);
    probe.answers(&["agents", "--json"], &mock, &until);

    fs::remove_file(&hold).unwrap();
    let record = idle_session(&probe, &short, &[number(&first["pid"])]);
    owned.record();
    assert_eq!(record["sessionId"], session.as_str());
    assert!(number(&record["startedAt"]) > number(&first["startedAt"]));
    job_becomes(&probe, &short, &states[2]["job"]);
    let restarted = listing(
        &restart["restarted"]["entry"],
        &probe,
        &short,
        "Say hello.",
        Some(&record),
    );
    for args in [&["agents", "--json"][..], &["agents", "--json", "--all"]] {
        probe.answers(args, &mock, &restarted);
    }
    // The resumed shell draws its conversation below the two notices of the crash.
    let output = wait_for(Duration::from_secs(30), "the resumed screen", || {
        let text = text_of(&probe.screen_output(&short));
        let crashed = text.find("[session crashed (exit 222)]")?;
        let restarting = text
            .find("[restarting this session in 10 seconds — anything typed before then is lost]")?;
        assert!(crashed < restarting, "{text}");
        text[restarting..].contains("Say hello.").then_some(text)
    });
    assert_eq!(
        output.matches("[session crashed").count(),
        1,
        "one crash: {output}"
    );
    assert_eq!(requests(&mock), sent, "the restart sent a request");
    assert_eq!(conversation(&probe, &session), turns, "the journal changed");
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    owned.end();
}

/// A crashed Session goes on in the conversation /clear began, with no request
/// (background-wake-120x40.json `scenarios.clear`, the step after-crash).
#[test]
fn a_crashed_session_goes_on_in_the_conversation_clear_began() {
    let (mut bench, short, second) = Bench::cleared();
    let first = bench.status(&short, "idle");
    crash(&bench, &short);
    assert_eq!(
        bench.restarted(&short, &first)["sessionId"],
        second.as_str()
    );
    wait_for(Duration::from_secs(30), "the resumed screen", || {
        let text = text_of(&bench.console(&short));
        let (_, resumed) = text.split_once("[restarting this session")?;
        (resumed.contains("SECOND_DONE") && !resumed.contains("FIRST_DONE")).then_some(())
    });
    assert_eq!(main_requests(&bench.mock).len(), 2);
    bench.owned.end();
}

/// A crashed Session whose job names a conversation it did not write itself is given up.
#[test]
fn a_crashed_session_is_given_up_when_its_conversation_is_not_its_own_word() {
    let (bench, short) = Bench::idle();
    crash(&bench, &short);
    let mut job = bench.job(&short);
    job["resumeSessionId"] = "75000000-1111-4222-8333-000000000075".into();
    bench.overwrite(&short, &job);
    wait_for(DELAY + SLACK, "the Session given up", || {
        (bench.job(&short)["state"] == "failed").then_some(())
    });
    assert_eq!(
        bench.job(&short)["detail"],
        "the job and its conversation name different Sessions"
    );
    // Its registration goes after the job is written.
    wait_for(SLACK, "its registration gone", || {
        bench.session(&short).is_none().then_some(())
    });
    bench.owned.end();
}

/// AC2 against worker-second-crash-piped.json run 3: the idle Session process is ended with status
/// 222, and its replacement once more. Each time the job keeps its id and a new worker registers;
/// the journal still holds the one Turn and nothing more is sent.
#[test]
fn a_session_crashed_twice_keeps_its_one_turn_and_registers_each_worker() {
    let fixture = recorded(SECOND);
    let expected = &fixture["expected"];
    let agents = recorded(AGENTS);
    let states = &agents["expected"]["afterRestart"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let script = probe.dirs.harness().join("first.sse");
    fs::write(
        &script,
        common::mock::text_script("msg_wsc_1", "BG_FIRST_DONE"),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        probe.dirs.harness(),
        &[
            "--reply",
            "ok",
            "--target-model",
            MAIN_MODEL,
            "--queue-events",
            script.to_str().unwrap(),
        ],
    );
    let short = after_a_turn(&probe, &mock, &mut owned, "BG_RESPAWN", "BG_FIRST_DONE");
    let session = session_of(&probe, &short);
    let sent = requests(&mock);
    let turns = conversation(&probe, &session);
    let users: Vec<_> = turns.iter().filter(|(kind, _)| kind == "user").collect();
    assert_eq!(users.len(), 1, "{turns:?}");

    let mut record = idle_session(&probe, &short, &[]);
    let mut seen = Vec::new();
    let mut workers = vec![worker_of(&probe, &short)];
    for attempt in [2, 3] {
        let pid = number(&record["pid"]);
        seen.push(pid);
        let started = processes::started(pid as u32).expect("the Session process");
        assert!(processes::end_with(pid as u32, started, 222));
        job_becomes(&probe, &short, &states["jobStates"][0]["job"]);
        assert_eq!(probe.job(&short)["detail"], "exit 222; respawning");
        let until = listing(
            &states["untilRestarted"]["entry"],
            &probe,
            &short,
            "BG_RESPAWN",
            None,
        );
        probe.answers(&["agents", "--json"], &mock, &until);

        let worker = replacement(&probe, &short, *workers.last().unwrap());
        owned.record();
        record = idle_session(&probe, &short, &seen);
        owned.record();
        let roster = probe.read("daemon/roster.json");
        assert_eq!(roster["workers"][&short]["attempt"], attempt);
        assert_eq!(
            probe.read("daemon.status.json")["workers"][&short]["pid"],
            worker.0
        );
        assert_eq!(
            fs::read_to_string(probe.profile.join(format!("daemon/pty-pids/{short}.pid"))).unwrap(),
            worker.0.to_string()
        );
        job_becomes(&probe, &short, &states["jobStates"][2]["job"]);
        let restarted = listing(
            &states["restarted"]["entry"],
            &probe,
            &short,
            "BG_RESPAWN",
            Some(&record),
        );
        for args in [&["agents", "--json"][..], &["agents", "--json", "--all"]] {
            probe.answers(args, &mock, &restarted);
        }
        workers.push(worker);
    }

    // A crash soon after the start is no failed start of the fullscreen renderer, which two of
    // them would turn off on this machine.
    let state = probe.read(".ryuzi.json");
    for key in [
        "fullscreenBootPending",
        "fullscreenBootStrikes",
        "fullscreenAutoDisabled",
    ] {
        assert!(state.get(key).is_none(), "{key}: {state}");
    }
    // expected.files: the Workspace holds nothing and the journal the one Turn.
    let workspace = expected["files"]["workspace"].as_array().unwrap();
    assert_eq!(
        common::entries_of(&probe.workspace).len(),
        workspace.len(),
        "the Workspace"
    );
    assert_eq!(conversation(&probe, &session), turns, "the journal changed");
    let journal = serde_json::to_string(&turns).unwrap();
    for entry in expected["files"]["journal"]["entries"].as_array().unwrap() {
        let content = &entry["message"]["content"];
        let text = content.as_str().or_else(|| content[0]["text"].as_str());
        assert_eq!(journal.matches(text.unwrap()).count(), 1, "{journal}");
    }
    // expected.providerRequests: the recording's five are its title, Turn, two classifications
    // and label; neither restart adds one.
    assert_eq!(expected["providerRequests"], 5);
    assert_eq!(requests(&mock), sent, "a restart sent a request");
    assert_eq!(main_requests(&mock).len(), 1);
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    owned.end();
}

/// AC2: an intentional shutdown cancels a pending restart. A stop while the restart waits ends
/// the Session at once and no worker replaces it through another interval, while the service
/// runs on for another Session; ending the service while that one's restart waits replaces it
/// neither.
#[test]
fn a_stop_or_the_services_end_cancels_a_pending_restart() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let other = after_a_turn(&probe, &mock, &mut owned, "Say hello again.", "unused");
    let service = service_of(&probe);
    let tree = Tree::record(&probe, &short, &mut owned);
    let kept = Tree::record(&probe, &other, &mut owned);
    let sent = requests(&mock);

    assert!(processes::end_with(tree.worker.0, tree.worker.1, CODE));
    wait_for(DELAY, "the crash", || {
        (probe.job(&short)["state"] == "crashed").then_some(())
    });
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    assert_eq!(
        job_state(&probe, &short),
        json!({"state": "stopped", "detail": "stopped", "tempo": "idle"})
    );
    let stopped_at = Instant::now();
    let replaced = |short: &str| {
        let roster = probe.read("daemon/roster.json");
        !roster["workers"][short].is_null()
    };
    assert!(!replaced(&short));
    assert!(probe.session(&short).is_none());
    assert!(!probe.exists(&format!("daemon/pty-pids/{short}.pid")));
    thread::sleep(DELAY + Duration::from_secs(3));
    assert!(stopped_at.elapsed() > DELAY);
    assert!(!replaced(&short), "a stopped Session was replaced");
    assert!(probe.session(&short).is_none());
    assert_eq!(probe.job(&short)["state"], "stopped");
    for (pid, started) in [kept.worker, kept.shell, kept.console] {
        assert!(processes::running(pid, started), "the other Session ended");
    }

    assert!(processes::end_with(kept.worker.0, kept.worker.1, CODE));
    wait_for(DELAY, "the other crash", || {
        (probe.job(&other)["state"] == "crashed").then_some(())
    });
    assert!(processes::end(service.0, service.1));
    thread::sleep(DELAY + Duration::from_secs(3));
    assert_eq!(worker_of(&probe, &other), kept.worker, "replaced");
    assert_eq!(probe.job(&other)["state"], "crashed");
    assert_eq!(requests(&mock), sent);
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    assert!(!log.contains("bg respawned"), "{log}");
    owned.end();
}

/// A worker that ends before its Session process registered and printed nothing is started once
/// more; one that does so again is given up as failed (chunk-dmyq58fg.js `onExit`), as the
/// recording's second run shows its listing (worker-second-crash-piped.json `negativePaths[0]`,
/// `exit 222 before init`).
#[test]
fn a_worker_that_ends_before_its_session_registers_is_given_up() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let first = probe.bg(&["--bg"], &mock);
    owned.record();
    let other = short_of(&first.stdout);
    registered(&probe, &other);

    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let short = &id[..8];
    let request = json!({"op":"dispatch","d":{"proto":1,"short":short,"sessionId":id,
        "cwd":probe.workspace,"prompt":"Say hello.","options":[],"createdAt":1,"source":"shell"}});
    let hold = probe.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    let (answer, connection) = probe.control_open(request);
    assert_eq!(answer["ok"], true, "{answer}");
    let tree = Tree::record(&probe, short, &mut owned);
    // The service waits up to five seconds for the Client's exit; this test is that Client.
    drop(connection);
    assert!(processes::end_with(tree.worker.0, tree.worker.1, 222));
    let worker = replacement(&probe, short, tree.worker);
    owned.record();
    job_becomes(
        &probe,
        short,
        &json!({"state": "resuming", "detail": "", "tempo": "active"}),
    );
    assert!(probe.session(short).is_none());
    assert!(processes::end_with(worker.0, worker.1, 222));
    job_becomes(
        &probe,
        short,
        &json!({"state": "failed", "detail": "exit 222 before init", "tempo": "idle"}),
    );
    wait_for(Duration::from_secs(10), "the worker to leave", || {
        probe.read("daemon/roster.json")["workers"][short]
            .is_null()
            .then_some(())
    });
    let run = probe.client(&["agents", "--json", "--all"], &mock);
    let listed: Vec<Value> = serde_json::from_str(&run.stdout).unwrap();
    let failed = listed.iter().find(|entry| entry["id"] == short).unwrap();
    assert_eq!(failed["state"], "failed");
    assert!(failed.get("pid").is_none() && failed.get("status").is_none());
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    let settled = format!("bg settled {short} (crashed): exit 222 before init");
    assert!(log.contains(&settled), "{log}");
    assert!(main_requests(&mock).is_empty());
    fs::remove_file(hold).unwrap();
    probe.answers(&["stop", &other], &mock, &format!("stopped {other}\n"));
    owned.end();
}

/// A replacement worker that cannot start is tried again after another ten seconds, under the same
/// Session id (chunk-dmyq58fg.js `doSpawn`, which schedules the next attempt, not measured).
#[test]
fn a_replacement_that_cannot_start_is_tried_again() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let first = idle_session(&probe, &short, &[]);
    let sent = requests(&mock);
    let tree = Tree::record(&probe, &short, &mut owned);
    let nonce = fs::read_to_string(probe.profile.join("daemon/pipe.key")).unwrap();
    let pipe = format!(r"\\.\pipe\ryuzi-daemon-{}-pty-{short}", nonce.trim());

    assert!(processes::end_with(tree.worker.0, tree.worker.1, CODE));
    tree.gone();
    // The test holds the terminal pipe, so that the next worker cannot serve its own.
    let (batches, _kept) = mpsc::channel();
    let holder = wait_for(Duration::from_secs(5), "the free pipe", || {
        fs::metadata(&pipe)
            .is_err()
            .then(|| served::serve(&pipe, batches.clone()))
    });
    let detail = wait_for(DELAY + SLACK, "the failed start", || {
        let job = probe.job(&short);
        let detail = job["detail"].as_str()?.to_owned();
        let waits = job["state"] == "failed" || detail.contains("its worker didn't start");
        waits.then_some(detail)
    });
    assert!(detail.ends_with("; respawning"), "{detail:?}");
    assert_eq!(probe.job(&short)["state"], "crashed");
    drop(fs::OpenOptions::new().write(true).open(&pipe).unwrap());
    holder.join().unwrap();

    let record = idle_session(&probe, &short, &[number(&first["pid"])]);
    owned.record();
    assert_eq!(record["sessionId"], first["sessionId"]);
    let roster = probe.read("daemon/roster.json");
    assert_eq!(roster["workers"][&short]["attempt"], 3);
    job_becomes(
        &probe,
        &short,
        &json!({"state": "running", "detail": "", "tempo": "idle"}),
    );
    assert_eq!(requests(&mock), sent);
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    owned.end();
}

/// Waits until the service has taken the worker of `short` off its list: the last it does when it
/// gives a Session up, after the job's record and the log.
fn worker_leaves(probe: &Probe, short: &str) {
    wait_for(Duration::from_secs(10), "the worker to leave", || {
        let roster = probe.read("daemon/roster.json");
        roster["workers"][short].is_null().then_some(())
    });
}

/// A replacement whose Session's process cannot open the conversation, which another process took
/// meanwhile, is given up with what that process printed, and not tried again
/// (chunk-dmyq58fg.js `preInitErrorTail`, not measured).
#[test]
fn a_session_that_cannot_resume_is_given_up_with_what_it_printed() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let session = session_of(&probe, &short);
    let tree = Tree::record(&probe, &short, &mut owned);
    assert!(processes::end_with(tree.worker.0, tree.worker.1, CODE));
    tree.gone();
    let journal = (fs::read_dir(probe.profile.join("projects"))
        .unwrap()
        .flatten())
    .map(|project| project.path().join(format!("{session}.jsonl")))
    .find(|path| path.exists())
    .expect("the journal");
    // The conversation now belongs to this test's process.
    let owner = std::process::id();
    let owner = json!({"pid": owner, "started": processes::started(owner), "nonce": "test"});
    fs::write(journal.with_extension("lock"), owner.to_string()).unwrap();

    let job = wait_for(DELAY + SLACK, "the Session to be given up", || {
        Some(probe.job(&short)).filter(|job| job["state"] == "failed")
    });
    worker_leaves(&probe, &short);
    let detail = job["detail"].as_str().unwrap();
    let printed = detail.strip_prefix("exit 1 before init — ");
    assert!(
        printed.is_some_and(|text| text.contains(&session)),
        "{detail:?}"
    );
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    assert_eq!(log.matches("bg respawned").count(), 1, "{log}");
    assert!(log.contains(&format!("bg settled {short} (crashed): {detail}")));
    owned.end();
}

/// A worker that ends while its Session asks about the environment's key is given up with what the
/// Session's process printed, but the key's characters that the question shows reach neither the
/// job nor the log: Ryuzi keeps a key's fingerprint alone (ADR 0010).
#[test]
fn a_worker_that_ends_at_the_key_question_leaves_the_key_out_of_its_reason() {
    let probe = Probe::seeded();
    let mut state = probe.read(".ryuzi.json");
    state["customApiKeyResponses"]["approved"] = json!([]);
    fs::write(probe.profile.join(".ryuzi.json"), state.to_string()).unwrap();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    let short = short_of(&launch.stdout);
    let tail = &probe.key[probe.key.len() - 20..];
    wait_for(Duration::from_secs(60), "the key's question", || {
        let text = text_of(&probe.screen_output(&short));
        (text.contains(tail) && text.contains("Do you want to use this API key?")).then_some(())
    });
    let tree = Tree::record(&probe, &short, &mut owned);
    assert!(processes::end_with(tree.worker.0, tree.worker.1, CODE));
    tree.gone();
    let job = wait_for(
        Duration::from_secs(10),
        "the Session to be given up",
        || Some(probe.job(&short)).filter(|job| job["state"] == "failed"),
    );
    let detail = job["detail"].as_str().unwrap();
    assert!(detail.starts_with("exit 222 before init — "), "{detail:?}");
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    for text in [detail, &log] {
        assert!(!text.contains(&tail[14..]), "{text:?}");
    }
    assert!(detail.contains("<token>"), "{detail:?}");
    owned.end();
}

/// A crashed Session whose program is no longer where the service was started from is given up at
/// once with the reference's reason, not tried again (chunk-dmyq58fg.js `doSpawn`, the `ENOENT`
/// branch, not measured).
#[test]
fn a_session_whose_program_is_gone_is_given_up_with_the_reason() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let program = probe.dirs.harness().join("ryuzi.exe");
    fs::copy(env!("CARGO_BIN_EXE_ryuzi"), &program).unwrap();
    let args = ["--bg", "Say hello."];
    let launch = run(probe.command_of(&program, &probe.workspace, &args, &mock));
    owned.record();
    assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
    let short = short_of(&launch.stdout);
    idle_session(&probe, &short, &[]);
    let tree = Tree::record(&probe, &short, &mut owned);
    fs::rename(&program, program.with_file_name("ryuzi.old")).unwrap();
    assert!(processes::end_with(tree.worker.0, tree.worker.1, CODE));
    tree.gone();
    let given_up = wait_for(DELAY + SLACK, "the failed start", || {
        let job = probe.job(&short);
        let detail = job["detail"].as_str()?.to_owned();
        (!detail.is_empty() && !detail.starts_with("exit 222"))
            .then_some((job["state"].clone(), detail))
    });
    let why = "Ryuzi is updating — run your command again to use the new version";
    assert_eq!(given_up, (json!("failed"), why.to_owned()));
    worker_leaves(&probe, &short);
    owned.end();
}

/// Attaches to the Session `short` at 120 by 40 and collects what the service then sends: the
/// console's output, and the last frame that ends the attachment (`e` ended, `k` replaced).
fn attached(probe: &Probe, short: &str, owned: &mut Owned) -> mpsc::Receiver<(u8, Vec<u8>)> {
    let key = |name: &str| fs::read_to_string(probe.profile.join("daemon").join(name)).unwrap();
    let name = format!(r"\\.\pipe\ryuzi-daemon-{}-control", key("pipe.key").trim());
    let request = json!({"proto": 1, "op": "attach", "auth": key("control.key").trim(),
        "short": short, "cols": 120, "rows": 40});
    let mut pipe = wait_for(Duration::from_secs(10), "the control pipe", || {
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&name)
            .ok()
    });
    writeln!(pipe, "{request}").unwrap();
    // Read the answer's line alone, so that no frame behind it is lost.
    let mut line = Vec::new();
    let mut byte = [0];
    while byte != *b"\n" {
        pipe.read_exact(&mut byte).unwrap();
        line.push(byte[0]);
    }
    let answer: Value = serde_json::from_slice(&line).unwrap();
    assert_eq!(answer["ok"], true, "{answer}");
    let (frames, received) = mpsc::channel();
    owned.readers.push(thread::spawn(move || loop {
        let mut head = [0; 5];
        if pipe.read_exact(&mut head).is_err() {
            return;
        }
        let mut payload =
            vec![0; u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize];
        if pipe.read_exact(&mut payload).is_err() || frames.send((head[0], payload)).is_err() {
            return;
        }
    }));
    received
}

/// A Client attached when its Session's worker crashes stays attached: it sees the two notices,
/// then the resumed Session drawn at its own size on the same connection, which ends only when
/// the Session is stopped (chunk-dmyq58fg.js `scheduleRespawn`, the attachers).
#[test]
fn an_attached_client_stays_through_a_restart() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let first = idle_session(&probe, &short, &[]);
    let tree = Tree::record(&probe, &short, &mut owned);
    let frames = attached(&probe, &short, &mut owned);
    let mut output = Vec::new();
    let read_until = |output: &mut Vec<u8>, what: &str, done: &dyn Fn(&str) -> bool| {
        let deadline = Instant::now() + DELAY + SLACK;
        while !done(&text_of(&String::from_utf8_lossy(output))) {
            let left = deadline.saturating_duration_since(Instant::now());
            let (kind, payload) = frames
                .recv_timeout(left)
                .unwrap_or_else(|error| panic!("{what}: {error}"));
            assert_eq!(kind, b'o', "{what}: the attachment ended");
            output.extend(payload);
        }
    };
    read_until(&mut output, "the screen", &|text| {
        text.contains("Say hello.")
    });
    assert!(processes::end_with(tree.worker.0, tree.worker.1, CODE));
    read_until(&mut output, "the notices", &|text| {
        text.contains("[session crashed (exit 222)]")
            && text.contains("[restarting this session in 10 seconds")
    });
    let noticed = output.len();
    let record = idle_session(&probe, &short, &[number(&first["pid"])]);
    owned.record();
    assert_eq!(record["sessionId"], first["sessionId"]);
    read_until(&mut output, "the resumed screen", &|text| {
        let after = text.rsplit("is lost]").next().unwrap_or_default();
        after.contains("Say hello.") && longest_rule(after) == 120
    });
    assert!(output.len() > noticed);
    let console = processes::children(worker_of(&probe, &short).0, worker_of(&probe, &short).1);
    let console = console
        .iter()
        .find(|child| child.exe == "conhost.exe")
        .unwrap();
    let line = processes::command_line(console.pid, console.started).unwrap();
    assert!(line.contains(" --width 120 --height 40 "), "{line}");
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    let last = loop {
        let (kind, _) = frames
            .recv_timeout(Duration::from_secs(10))
            .expect("the attachment's end");
        if kind != b'o' {
            break kind;
        }
    };
    assert_eq!(last, b'e');
    owned.end();
}

/// Once its process runs, a restarted Session is the one that writes its job (ADR 0089, "One
/// writer"), so what it says of its Turn stands. The Session here crashed before it had a
/// journal, and its replacement runs the prompt.
#[test]
fn what_a_restarted_session_says_of_its_job_stands() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let done = json!({"state": "done", "detail": "said hello", "output": {"result": "hello"}});
    let mock = MockProvider::start_with(
        probe.dirs.harness(),
        &[
            "--target-model",
            "claude-haiku-5-5",
            "--reply",
            "Hello from the mock.",
            "--respond",
            r#"reply:{"title": "Greeting"}"#,
            "--respond",
            &format!("reply:{done}"),
            "--respond",
            "reply:greeting reply",
        ],
    );
    let mut command = probe.command(&probe.workspace, &["--bg"], &mock);
    command.env("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5");
    let first = run(command);
    owned.record();
    let other = short_of(&first.stdout);
    registered(&probe, &other);

    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let short = &id[..8];
    let request = json!({"op":"dispatch","d":{"proto":1,"short":short,"sessionId":id,
        "cwd":probe.workspace,"prompt":"Say hello.","options":[],"createdAt":1,"source":"shell"}});
    let hold = probe.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    let (answer, connection) = probe.control_open(request);
    assert_eq!(answer["ok"], true, "{answer}");
    let tree = Tree::record(&probe, short, &mut owned);
    drop(connection);
    assert!(processes::end_with(tree.worker.0, tree.worker.1, 222));
    fs::remove_file(hold).unwrap();
    replacement(&probe, short, tree.worker);
    owned.record();
    wait_for(Duration::from_secs(60), "the label", || {
        (probe.job(short)["name"] == "greeting reply").then_some(())
    });
    idle_session(&probe, short, &[]);
    // The service looks at a restarted Session every 100 ms.
    thread::sleep(Duration::from_secs(1));
    assert_eq!(
        job_state(&probe, short),
        json!({"state": "done", "detail": "said hello", "tempo": "idle"})
    );
    for short in [short, &other] {
        probe.answers(&["stop", short], &mock, &format!("stopped {short}\n"));
    }
    assert_eq!(probe.job(short)["state"], "done");
    owned.end();
}
