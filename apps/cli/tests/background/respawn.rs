//! `respawn <id>` and `respawn --all` start background Sessions again under their ids (ticket
//! f12-background-and-delegated-work/19, R48), at seam AS4: a temporary profile and Workspace, the
//! piped Client, and what `agents --json`, the job, the journal and the mock Provider then show,
//! against tests/fixtures/background/respawn-piped.json and, for one running job,
//! worker-second-crash-piped.json `expected.respawn`.
//!
//! The recording names a Session by its label, which ticket 21 sends, so Ryuzi's keeps its prompt
//! as its name.

use super::restart::{after_a_turn, conversation, idle_session, job_state, requests};
use super::*;

const RESPAWN: &str = include_str!("../../../../tests/fixtures/background/respawn-piped.json");
const SECOND: &str =
    include_str!("../../../../tests/fixtures/background/worker-second-crash-piped.json");
const OPTIONS: &str =
    include_str!("../../../../tests/fixtures/background/bg-launch-options-piped.json");
/// The recording's Sessions.
const A: &str = "a1900000-1111-4222-8333-000000000001";
const B: &str = "b2000000-1111-4222-8333-000000000002";
const C: &str = "a1910000-1111-4222-8333-000000000003";

/// The Client's status and streams for `args` are the recorded ones of `expected`, with each
/// placeholder of `values` replaced and Ryuzi's name (ADR 0003).
fn answers_as(
    probe: &Probe,
    mock: &MockProvider,
    args: &[&str],
    expected: &Value,
    values: &[(&str, &str)],
) {
    let text = |key: &str| {
        (values.iter()).fold(ryuzi(&expected[key]), |text, (name, value)| {
            text.replace(name, value)
        })
    };
    let run = probe.client(args, mock);
    assert_eq!(
        (run.status.code().map(i64::from), run.stdout, run.stderr),
        (
            expected["exitCode"].as_i64(),
            text("stdoutUtf8"),
            text("stderrUtf8")
        ),
        "{args:?}"
    );
}

/// Takes the seeded conversation `id` into the background from `folder`, with `prompt` if given,
/// and waits until its process waits at its prompt with the Turn done.
fn taken(
    probe: &Probe,
    mock: &MockProvider,
    owned: &mut Owned,
    folder: &Path,
    id: &str,
    prompt: Option<&str>,
) -> String {
    let mut args = vec!["--bg", "--resume", id];
    args.extend(prompt);
    let launch = run(probe.command(folder, &args, mock));
    owned.record();
    assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
    let short = id[..8].to_owned();
    if let Some(prompt) = prompt {
        wait_for(Duration::from_secs(60), "the Turn's end", || {
            let journal = probe.journal(id)?;
            let at = journal.find(prompt)?;
            journal[at..]
                .contains(r#""type":"assistant""#)
                .then_some(())
        });
    }
    idle_session(probe, &short, &[]);
    owned.record();
    short
}

/// Seeds the conversation `id` from `folder` in print mode, as the recording does.
fn seeded(probe: &Probe, mock: &MockProvider, folder: &Path, id: &str) {
    let args = ["-p", "--session-id", id, "Seed."];
    let seed = run(probe.command(folder, &args, mock));
    assert_eq!(seed.status.code(), Some(0), "{}", seed.stderr);
}

/// The Session process of `short` as `agents --json` lists it: its pid and its entry.
fn listed(probe: &Probe, mock: &MockProvider) -> Vec<Value> {
    let run = probe.client(&["agents", "--json"], mock);
    serde_json::from_str(&run.stdout).unwrap_or_else(|_| panic!("{}{}", run.stdout, run.stderr))
}

fn entry_of<'a>(entries: &'a [Value], short: &str) -> &'a Value {
    (entries.iter())
        .find(|entry| entry["id"] == short)
        .unwrap_or_else(|| panic!("{short} is not listed: {entries:?}"))
}

/// The pid of the idle Session process of `short`.
fn pid(probe: &Probe, short: &str) -> u64 {
    number(&idle_session(probe, short, &[])["pid"])
}

/// The command line of the Session process of `short`.
fn command_line(probe: &Probe, short: &str) -> String {
    let pid = pid(probe, short) as u32;
    let started = processes::started(pid).expect("the Session process");
    processes::command_line(pid, started).expect("its command line")
}

/// Waits past the time within which a job no worker holds yet is not read as failed.
fn past_its_start(probe: &Probe, short: &str) {
    let created = number(&probe.job(short)["createdAt"]);
    let now = || std::time::UNIX_EPOCH.elapsed().unwrap().as_millis() as u64;
    wait_for(Duration::from_secs(10), "the job's start to pass", || {
        (now() >= created + 5_500).then_some(())
    });
}

/// Stops each of `shorts`, the Sessions that survive, and waits for the service to exit.
fn stop_each(probe: &Probe, mock: &MockProvider, shorts: &[&str]) {
    let service = service_of(probe);
    for short in shorts {
        probe.answers(&["stop", short], mock, &format!("stopped {short}\n"));
    }
    service_gone(probe, service);
}

/// Writes the lock of another writer of the conversation `id`, as a print run holds it, for which
/// this test's process stands, and returns its path.
fn other_writer(probe: &Probe, id: &str) -> PathBuf {
    let projects = fs::read_dir(probe.profile.join("projects")).unwrap();
    let journal = (projects.flatten())
        .map(|project| project.path().join(format!("{id}.jsonl")))
        .find(|path| path.is_file())
        .unwrap();
    let own = std::process::id();
    let owner = json!({"pid": own, "started": processes::started(own), "nonce": "another"});
    let lock = journal.with_extension("lock");
    fs::write(&lock, owner.to_string()).unwrap();
    lock
}

/// Each process of `tree` is gone. The next worker serves its terminal pipe under the same name.
fn ended(tree: &Tree) {
    for (pid, started) in [tree.worker, tree.console, tree.shell] {
        let gone = processes::ends_within(pid, started, Duration::from_secs(15));
        assert!(gone, "{pid} still runs");
    }
}

/// AC1: one running job is restarted with the recorded bytes: a new process, the same id and
/// conversation, no request; the other job keeps its process.
#[test]
fn respawn_restarts_one_session_under_its_id_and_leaves_the_other() {
    let recording = recorded(RESPAWN);
    let second = recorded(SECOND);
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let ws = probe.workspace.clone();
    for id in [A, B] {
        seeded(&probe, &mock, &ws, id);
    }
    let a = taken(&probe, &mock, &mut owned, &ws, A, Some("RSP_A"));
    let b = taken(&probe, &mock, &mut owned, &ws, B, Some("RSP_B"));
    let (old, kept) = (pid(&probe, &a), pid(&probe, &b));
    let tree = Tree::record(&probe, &a, &mut owned);
    let other = worker_of(&probe, &b);
    let sent = requests(&mock);
    let conversations = [conversation(&probe, A), conversation(&probe, B)];
    let jobs = [job_state(&probe, &a), job_state(&probe, &b)];
    let before = listed(&probe, &mock);

    let values = [("{short}", a.as_str()), ("{a}", a.as_str())];
    answers_as(
        &probe,
        &mock,
        &["respawn", &a],
        &second["expected"]["respawn"],
        &values,
    );
    owned.record();
    ended(&tree);
    let record = idle_session(&probe, &a, &[old]);
    owned.record();
    assert_eq!(record["sessionId"], A);
    assert_ne!(worker_of(&probe, &a), tree.worker);
    assert_eq!((pid(&probe, &b), worker_of(&probe, &b)), (kept, other));

    let after = listed(&probe, &mock);
    let ids: Vec<&Value> = after.iter().map(|entry| &entry["id"]).collect();
    assert_eq!(ids, [&json!(b), &json!(a)], "by the new start: {after:?}");
    assert_eq!(entry_of(&after, &b), entry_of(&before, &b));
    let entry = entry_of(&after, &a);
    assert_eq!(
        (&entry["sessionId"], &entry["name"], &entry["state"]),
        (&json!(A), &entry_of(&before, &a)["name"], &json!("working"))
    );
    assert_eq!(
        (&entry["status"], &entry["pid"]),
        (&json!("idle"), &record["pid"])
    );
    assert!(number(&entry["startedAt"]) > number(&entry_of(&before, &a)["startedAt"]));
    assert_eq!([job_state(&probe, &a), job_state(&probe, &b)], jobs);
    // The end of its process is its first terminal time (`expected.jobTimes`).
    let first = probe.job(&a)["firstTerminalAt"].clone();
    assert!(number(&first) > number(&entry_of(&before, &a)["startedAt"]));
    assert!(probe.job(&b).get("firstTerminalAt").is_none());

    answers_as(
        &probe,
        &mock,
        &["respawn", &a, "extra"],
        &recording["expected"]["extraArguments"],
        &values,
    );
    owned.record();
    idle_session(&probe, &a, &[old, number(&record["pid"])]);
    assert_eq!(probe.job(&a)["firstTerminalAt"], first);
    assert_eq!(requests(&mock), sent, "a respawn sent a request");
    assert_eq!(
        [conversation(&probe, A), conversation(&probe, B)],
        conversations
    );
    stop_each(&probe, &mock, &[&a, &b]);
    owned.end();
}

/// AC2 against respawn-piped.json: the refusals start no service; `--all` with no job does; with
/// jobs it restarts each that has not ended, in id order, and `<id>` also restarts a stopped one.
#[test]
fn respawn_all_restarts_every_session_that_has_not_ended() {
    let recording = recorded(RESPAWN);
    let expected = &recording["expected"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let ws = probe.workspace.clone();
    for (name, args) in [
        ("usage", &["respawn"][..]),
        ("unknownId", &["respawn", "00000000"]),
        ("unknownOption", &["respawn", "--bogus"]),
    ] {
        answers_as(&probe, &mock, args, &expected[name], &[]);
    }
    assert!(
        !probe.exists("daemon.lock"),
        "a refusal started the service"
    );

    let none = &expected["allNoJobs"];
    answers_as(&probe, &mock, &["respawn", "--all"], none, &[]);
    owned.record();
    assert!(probe.exists("daemon.lock"));
    probe.answers(&["respawn", "--all"], &mock, &ryuzi(&none["stdoutUtf8"]));
    // A job folder without a record.
    fs::create_dir_all(probe.profile.join("jobs/deadbeef")).unwrap();
    let missing = probe.client(&["respawn", "deadbeef"], &mock);
    assert_eq!(
        (missing.status.code(), missing.stderr.as_str()),
        (
            Some(1),
            "Can't restart this session — its saved state is missing\n"
        )
    );

    for id in [B, A, C] {
        seeded(&probe, &mock, &ws, id);
    }
    let b = taken(&probe, &mock, &mut owned, &ws, B, Some("RSP_B"));
    let a = taken(&probe, &mock, &mut owned, &ws, A, None);
    let pids = [pid(&probe, &a), pid(&probe, &b)];
    let sent = requests(&mock);
    let turns = [conversation(&probe, A), conversation(&probe, B)];
    answers_as(
        &probe,
        &mock,
        &["respawn", "--all"],
        &expected["respawnAll"],
        &[],
    );
    owned.record();
    idle_session(&probe, &a, &pids);
    idle_session(&probe, &b, &pids);
    owned.record();
    let after = listed(&probe, &mock);
    assert_eq!(
        [
            &entry_of(&after, &a)["state"],
            &entry_of(&after, &b)["state"]
        ],
        ["blocked", "working"]
    );
    assert_eq!(
        [
            &entry_of(&after, &a)["sessionId"],
            &entry_of(&after, &b)["sessionId"]
        ],
        [A, B]
    );
    assert_eq!(requests(&mock), sent, "a respawn sent a request");
    assert_eq!([conversation(&probe, A), conversation(&probe, B)], turns);

    let c = taken(&probe, &mock, &mut owned, &ws, C, Some("RSP_C"));
    answers_as(
        &probe,
        &mock,
        &["respawn", "a19"],
        &expected["ambiguous"],
        &[],
    );
    answers_as(
        &probe,
        &mock,
        &["respawn", A],
        &expected["fullId"],
        &[("{S}", A)],
    );
    probe.answers(&["stop", &b], &mock, &format!("stopped {b}\n"));
    let stopped = probe.job(&b);
    let sent = requests(&mock);
    let turns = conversation(&probe, B);
    let pids = [pid(&probe, &a), pid(&probe, &c)];
    answers_as(
        &probe,
        &mock,
        &["respawn", "--all"],
        &expected["respawnAllOneStopped"],
        &[],
    );
    owned.record();
    idle_session(&probe, &a, &pids);
    idle_session(&probe, &c, &pids);
    owned.record();
    assert_eq!(probe.job(&b), stopped, "--all changed a stopped job");
    assert!(probe.session(&b).is_none());

    answers_as(&probe, &mock, &["respawn", &b], &expected["stopped"], &[]);
    owned.record();
    assert_eq!(idle_session(&probe, &b, &[])["sessionId"], B);
    owned.record();
    let job = probe.job(&b);
    assert_eq!(
        job_state(&probe, &b),
        json!({"state": "running", "detail": "", "tempo": "idle"})
    );
    assert!(job.get("lastTerminalAt").is_none(), "{job}");
    assert_eq!(job["firstTerminalAt"], stopped["firstTerminalAt"]);
    assert_eq!(job["createdAt"], stopped["createdAt"]);
    let after = listed(&probe, &mock);
    let entry = entry_of(&after, &b);
    assert_eq!(
        [&entry["state"], &entry["status"], &entry["sessionId"]],
        ["working", "idle", B]
    );
    assert_eq!(requests(&mock), sent, "a respawn sent a request");
    assert_eq!(conversation(&probe, B), turns);

    for short in [&a, &b, &c] {
        probe.answers(&["stop", short], &mock, &format!("stopped {short}\n"));
    }
    answers_as(
        &probe,
        &mock,
        &["respawn", "--all"],
        &expected["respawnAllAllStopped"],
        &[],
    );
    // A service that had Sessions exits five seconds after the last.
    let service = service_of(&probe);
    service_gone(&probe, service);
    answers_as(
        &probe,
        &mock,
        &["respawn", &a],
        &expected["coldService"],
        &[("{a}", &a)],
    );
    owned.record();
    idle_session(&probe, &a, &[]);
    assert_eq!(requests(&mock), sent, "a respawn sent a request");
    stop_each(&probe, &mock, &[&a]);
    owned.end();
}

/// AC2: a folder that is no longer trusted, or no longer there, is refused before anything of its
/// Session is ended or changed, and `--all` goes on with the others.
#[test]
fn respawn_refuses_an_untrusted_or_gone_folder_and_ends_nothing_of_it() {
    let recording = recorded(RESPAWN);
    let expected = &recording["expected"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let ws = probe.workspace.clone();
    let other = probe.dirs.harness().join("other");
    fs::create_dir_all(&other).unwrap();
    let trust = |trusted: bool| {
        let mut state = probe.read(".ryuzi.json");
        let key = other.to_string_lossy().replace('\\', "/");
        state["projects"][key] = json!({"hasTrustDialogAccepted": trusted});
        fs::write(probe.profile.join(".ryuzi.json"), state.to_string()).unwrap();
    };
    trust(true);
    seeded(&probe, &mock, &ws, A);
    seeded(&probe, &mock, &other, B);
    let a = taken(&probe, &mock, &mut owned, &ws, A, Some("RSP_A"));
    let b = taken(&probe, &mock, &mut owned, &other, B, Some("RSP_B"));
    trust(false);
    let folder = probe.job(&b)["cwd"].as_str().unwrap().to_owned();
    let values = [("{other}", folder.as_str())];
    let (old, kept) = (pid(&probe, &a), pid(&probe, &b));
    let worker = worker_of(&probe, &b);
    let job = probe.job(&b);
    let untrusted = &expected["untrusted"];
    answers_as(
        &probe,
        &mock,
        &["respawn", "--all"],
        &untrusted["respawnAll"],
        &values,
    );
    owned.record();
    idle_session(&probe, &a, &[old]);
    owned.record();
    answers_as(
        &probe,
        &mock,
        &["respawn", &b],
        &untrusted["respawn"],
        &values,
    );
    assert_eq!((pid(&probe, &b), worker_of(&probe, &b)), (kept, worker));
    assert_eq!(probe.job(&b), job);

    // Both Sessions die with their service, and the folder goes.
    past_its_start(&probe, &b);
    owned.end();
    let mut owned = Owned::new(&probe);
    wait_for(Duration::from_secs(10), "the folder to be free", || {
        fs::remove_dir_all(&other).ok()
    });
    answers_as(
        &probe,
        &mock,
        &["respawn", "--all"],
        &expected["dead"]["respawnAll"],
        &[],
    );
    owned.record();
    let gone = &expected["dead"]["goneFolder"];
    let refused = probe.client(&["respawn", &b], &mock);
    let line = ryuzi(&gone["stderrUtf8"]).replace(STARTING, "");
    assert_eq!(
        (refused.status.code(), refused.stdout, refused.stderr),
        (Some(1), String::new(), line.replace(r"{ws}\gone", &folder))
    );
    assert_eq!(probe.job(&b), job);
    owned.end();
}

/// AC3 against respawn-piped.json `expected.heldTurn`: a Session in a Turn is restarted at once.
/// Its prompt stays in the journal, whose every line is whole, without a reply; nothing is sent
/// again, and the job waits for a prompt.
#[test]
fn respawn_ends_a_held_turn_and_sends_nothing_again() {
    let recording = recorded(RESPAWN);
    let held = &recording["expected"]["heldTurn"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();
    let launch = probe.bg(&["--bg", "HELD_PROMPT"], &mock);
    owned.record();
    let short = short_of(&launch.stdout);
    let session = session_of(&probe, &short);
    wait_for(Duration::from_secs(60), "the held request", || {
        (main_requests(&mock).len() == 1).then_some(())
    });
    let busy = registered(&probe, &short);
    assert_eq!(busy["status"], "busy");
    // The title's request goes out beside the Turn's.
    thread::sleep(Duration::from_secs(2));
    let sent = requests(&mock);
    let tree = Tree::record(&probe, &short, &mut owned);
    let before = probe.job(&short);
    for key in ["state", "tempo", "detail"] {
        assert_eq!(before[key], held["job"]["before"][key], "{key}");
    }

    let asked = Instant::now();
    answers_as(
        &probe,
        &mock,
        &["respawn", &short],
        held,
        &[("{a}", &short)],
    );
    // The reply is still held, so it did not wait for the Turn (recorded: under half a second).
    assert!(asked.elapsed() < Duration::from_secs(10), "it waited");
    owned.record();
    ended(&tree);
    let record = idle_session(&probe, &short, &[number(&busy["pid"])]);
    owned.record();
    assert_eq!(record["sessionId"], session.as_str());
    thread::sleep(Duration::from_secs(3));
    assert_eq!(requests(&mock), sent, "the restart sent a request");

    let journal = probe.journal(&session).expect("the journal");
    assert!(journal.ends_with('\n'), "{journal:?}");
    for line in journal.lines() {
        serde_json::from_str::<Value>(line).unwrap_or_else(|error| panic!("{error}: {line:?}"));
    }
    let turns = conversation(&probe, &session);
    assert!(
        turns.iter().all(|(kind, _)| kind == "user"),
        "a reply: {turns:?}"
    );
    let prompts = serde_json::to_string(&turns).unwrap();
    assert_eq!(prompts.matches("HELD_PROMPT").count(), 1, "{prompts}");

    let job = probe.job(&short);
    for (key, value) in held["job"]["after"].as_object().unwrap() {
        assert_eq!(&job[key], value, "{key}");
    }
    let after = listed(&probe, &mock);
    let entry = entry_of(&after, &short);
    assert_eq!([&entry["status"], &entry["state"]], ["idle", "blocked"]);
    assert!(number(&entry["startedAt"]) > number(&busy["startedAt"]));
    stop_each(&probe, &mock, &[&short]);
    owned.end();
}

/// respawn-piped.json `expected.fresh`: a Session without a conversation starts anew under its id
/// with its permission mode, also once stopped.
#[test]
fn respawn_starts_a_session_without_a_conversation_with_its_permission_mode() {
    let recording = recorded(RESPAWN);
    let fresh = &recording["expected"]["fresh"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = probe.bg(&["--bg", "--permission-mode", "plan"], &mock);
    owned.record();
    let short = short_of(&launch.stdout);
    let session = session_of(&probe, &short);
    let taken = format!("--session-id {session} --permission-mode plan");
    let old = pid(&probe, &short);
    let line = command_line(&probe, &short);
    assert!(line.ends_with(&taken), "{line}");
    let values = [("{short}", short.as_str())];
    answers_as(&probe, &mock, &["respawn", &short], fresh, &values);
    owned.record();
    let record = idle_session(&probe, &short, &[old]);
    owned.record();
    assert_eq!(record["sessionId"], session.as_str());
    let line = command_line(&probe, &short);
    assert!(line.ends_with(&taken), "{line}");
    assert_eq!(
        probe.job(&short)["respawnFlags"],
        json!(["--permission-mode", "plan"])
    );
    let after = listed(&probe, &mock);
    let entry = entry_of(&after, &short);
    assert_eq!([&entry["status"], &entry["state"]], ["idle", "blocked"]);

    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    answers_as(&probe, &mock, &["respawn", &short], fresh, &values);
    owned.record();
    idle_session(&probe, &short, &[]);
    owned.record();
    let line = command_line(&probe, &short);
    assert!(line.ends_with(&taken), "{line}");
    assert_eq!(requests(&mock), 0, "a respawn sent a request");
    stop_each(&probe, &mock, &[&short]);
    owned.end();
}

/// respawn-piped.json `expected.crashed`: a crashed Session is restarted at once, and only once.
#[test]
fn respawn_restarts_a_crashed_session_at_once_and_only_once() {
    let recording = recorded(RESPAWN);
    let crashed = &recording["expected"]["crashed"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let session = session_of(&probe, &short);
    let old = pid(&probe, &short);
    let turns = conversation(&probe, &session);
    let sent = requests(&mock);
    let tree = Tree::record(&probe, &short, &mut owned);
    assert!(processes::end_with(tree.worker.0, tree.worker.1, 222));
    wait_for(Duration::from_secs(8), "the crash", || {
        (probe.job(&short)["state"] == "crashed").then_some(())
    });
    let detail = probe.job(&short)["detail"].clone();

    let asked = Instant::now();
    answers_as(
        &probe,
        &mock,
        &["respawn", &short],
        crashed,
        &[("{a}", &short)],
    );
    owned.record();
    idle_session(&probe, &short, &[old]);
    owned.record();
    assert!(asked.elapsed() < Duration::from_secs(10), "it waited");
    let after = &crashed["job"]["after"];
    assert_eq!(
        job_state(&probe, &short),
        json!({"state": after["state"], "detail": detail, "tempo": after["tempo"]})
    );
    let worker = worker_of(&probe, &short);
    thread::sleep(Duration::from_secs(12));
    assert_eq!(worker_of(&probe, &short), worker, "restarted again");
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    assert!(!log.contains("bg respawned"), "{log}");
    assert_eq!(requests(&mock), sent);
    assert_eq!(conversation(&probe, &session), turns);
    stop_each(&probe, &mock, &[&short]);
    owned.end();
}

/// A process whose stop the service cannot confirm is not restarted beside (chunk-06334fgv.js
/// `lRc`, not measured).
#[test]
fn respawn_says_when_it_cannot_confirm_the_running_process_ended() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let mut command = probe.command(&probe.workspace, &["--bg"], &mock);
    command.env("RYUZI_TEST_DAEMON_FAULT", "kill");
    let launch = run(command);
    owned.record();
    let short = short_of(&launch.stdout);
    let old = pid(&probe, &short);
    let line = format!("{short}: still running — couldn't confirm restart, retry in a moment\n");
    for args in [&["respawn", &short][..], &["respawn", "--all"]] {
        let run = probe.client(args, &mock);
        assert_eq!(
            (run.status.code(), run.stdout.as_str(), run.stderr.as_str()),
            (Some(1), "", line.as_str()),
            "{args:?}"
        );
    }
    assert_eq!(pid(&probe, &short), old);
    owned.end();
}

/// A Session that a stop ended before its first Turn has no conversation, so `respawn` starts it
/// with the prompt it never sent, and its job is busy with it (chunk-jf5bp8cv.js `Aqi`, `intent`;
/// not measured).
#[test]
fn respawn_sends_the_prompt_a_stop_kept_back() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let first = short_of(&probe.bg(&["--bg"], &mock).stdout);
    owned.record();
    let id = "0c19c19c-1111-4222-8333-c19c19c00001";
    let (short, unsent) = (&id[..8], "Say hello.");
    let hold = probe.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    let answer = probe.control(json!({"op": "dispatch", "d": {
        "proto": 1, "short": short, "sessionId": id, "cwd": probe.workspace, "prompt": unsent,
        "options": [], "createdAt": 1, "source": "shell",
    }}));
    owned.record();
    assert_eq!(answer["ok"], true, "{answer}");
    probe.answers(&["stop", short], &mock, &format!("stopped {short}\n"));
    fs::remove_file(hold).unwrap();
    assert!(probe.journal(id).is_none());
    assert!(main_requests(&mock).is_empty());

    let run = probe.client(&["respawn", short], &mock);
    owned.record();
    assert_eq!(run.stdout, format!("restarted {short}\n"), "{}", run.stderr);
    let job = probe.job(short);
    assert_eq!(
        job_state(&probe, short),
        json!({"state": "running", "detail": unsent, "tempo": "active"})
    );
    assert!(job.get("lastTerminalAt").is_none(), "{job}");
    wait_for(Duration::from_secs(60), "the first Turn", || {
        let journal = probe.journal(id)?;
        journal.contains(r#""type":"assistant""#).then_some(())
    });
    owned.record();
    let turns = main_requests(&mock);
    assert_eq!(turns.len(), 1, "{turns:?}");
    assert!(last_user_text(&turns[0]).contains(unsent), "{turns:?}");

    // Its conversation goes on from here: nothing is sent again.
    let old = pid(&probe, short);
    let run = probe.client(&["respawn", short], &mock);
    owned.record();
    assert_eq!(run.stdout, format!("restarted {short}\n"), "{}", run.stderr);
    idle_session(&probe, short, &[old]);
    assert_eq!(main_requests(&mock).len(), 1, "a respawn sent a Turn");
    stop_each(&probe, &mock, &[&first, short]);
    owned.end();
}

/// One writer per Session (ADR 0010): a stopped Session whose conversation another process has
/// open is refused in the reference's words and nothing starts (chunk-jf5bp8cv.js `Aqi`,
/// `resume_session_live_elsewhere`; chunk-brsxhrk4.js `GHo`; not measured).
#[test]
fn respawn_refuses_a_conversation_another_process_has_open() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let ws = probe.workspace.clone();
    seeded(&probe, &mock, &ws, A);
    let a = taken(&probe, &mock, &mut owned, &ws, A, None);
    let kept = short_of(&probe.bg(&["--bg"], &mock).stdout);
    owned.record();
    probe.answers(&["stop", &a], &mock, &format!("stopped {a}\n"));
    let refused = |line: &str| {
        let job = probe.job(&a);
        let run = probe.client(&["respawn", &a], &mock);
        assert_eq!(
            (run.status.code(), run.stdout.as_str(), run.stderr.as_str()),
            (Some(1), "", line)
        );
        assert_eq!(probe.job(&a), job);
        assert!(probe.read("daemon/roster.json")["workers"][&a].is_null());
    };

    // An interactive Session's registration, for which the mock's live process stands.
    let sessions = probe.profile.join("sessions");
    let held = sessions.join(format!("{}.json", mock.pid()));
    let mut record =
        json!({"sessionId": A, "kind": "interactive", "cwd": probe.workspace, "startedAt": 1});
    fs::write(&held, record.to_string()).unwrap();
    refused("Can't open — this session is running in another terminal\n");
    // A shell that left its conversation to the job does not hold it.
    record["parkedJobId"] = json!(a);
    fs::write(&held, record.to_string()).unwrap();
    probe.answers(&["respawn", &a], &mock, &format!("restarted {a}\n"));
    owned.record();
    idle_session(&probe, &a, &[]);
    owned.record();
    fs::remove_file(held).unwrap();
    probe.answers(&["stop", &a], &mock, &format!("stopped {a}\n"));

    // A writer's lock alone, as a print run holds it.
    let lock = other_writer(&probe, A);
    refused(
        "This conversation is already open in another running Ryuzi session — use that one, or \
         close it and try again\n",
    );
    fs::remove_file(lock).unwrap();
    stop_each(&probe, &mock, &[&kept]);
    owned.end();
}

/// A saved job must still name the Session its worker runs (ADR 0089): the process is left alone.
#[test]
fn respawn_refuses_a_job_of_another_session() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = short_of(&probe.bg(&["--bg"], &mock).stdout);
    owned.record();
    let old = pid(&probe, &short);
    let worker = worker_of(&probe, &short);
    let mut job = probe.job(&short);
    job["sessionId"] = json!(format!("{short}-1111-4222-8333-000000000009"));
    job["resumeSessionId"] = job["sessionId"].clone();
    let path = probe.profile.join(format!("jobs/{short}/state.json"));
    fs::write(&path, job.to_string()).unwrap();
    let run = probe.client(&["respawn", &short], &mock);
    owned.record();
    assert_eq!(
        (run.status.code(), run.stdout.as_str(), run.stderr.as_str()),
        (
            Some(1),
            "",
            "the job and its conversation name different Sessions\n"
        )
    );
    assert_eq!(
        (pid(&probe, &short), worker_of(&probe, &short)),
        (old, worker)
    );
    assert_eq!(probe.job(&short), job);
    owned.end();
}

/// A `respawn` that lands while a crashed worker is being replaced takes the Session over from
/// the replacement: one try restarts it, and one worker runs.
#[test]
fn respawn_takes_over_from_a_replacement_that_starts() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let old = pid(&probe, &short);
    let sent = requests(&mock);
    let tree = Tree::record(&probe, &short, &mut owned);
    // The service holds the replacement once its worker runs, while the file is there.
    let hold = probe.profile.join(format!("hold-again-{short}"));
    fs::write(&hold, "").unwrap();
    assert!(processes::end_with(tree.worker.0, tree.worker.1, 222));
    wait_for(Duration::from_secs(40), "the held replacement", || {
        probe.exists(&format!("held-again-{short}")).then_some(())
    });
    owned.record();
    let mut client = probe
        .command(&probe.workspace, &["respawn", &short], &mock)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while client.try_wait().unwrap().is_none() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
    fs::remove_file(&hold).unwrap();
    let run = client.wait_with_output().unwrap();
    owned.record();
    assert_eq!(
        (
            run.status.code(),
            String::from_utf8_lossy(&run.stdout).into_owned(),
            String::from_utf8_lossy(&run.stderr).into_owned()
        ),
        (Some(0), format!("restarted {short}\n"), String::new())
    );
    let record = idle_session(&probe, &short, &[old]);
    owned.record();
    let worker = worker_of(&probe, &short);
    assert_eq!(probe.job(&short)["state"], "running");
    thread::sleep(Duration::from_secs(12));
    assert_eq!(worker_of(&probe, &short), worker, "restarted again");
    assert_eq!(pid(&probe, &short), number(&record["pid"]));
    assert_eq!(requests(&mock), sent, "a respawn sent a request");
    stop_each(&probe, &mock, &[&short]);
    owned.end();
}

/// A stop waits for no other Session's start.
#[test]
fn a_stop_does_not_wait_for_another_session_that_starts() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let ws = probe.workspace.clone();
    seeded(&probe, &mock, &ws, A);
    let other = short_of(&probe.bg(&["--bg"], &mock).stdout);
    owned.record();
    idle_session(&probe, &other, &[]);
    let a = &A[..8];
    let hold = probe.profile.join(format!("hold-start-{a}"));
    fs::write(&hold, "").unwrap();
    let mut client = probe
        .command(&ws, &["--bg", "--resume", A], &mock)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for(Duration::from_secs(40), "the held start", || {
        probe.exists(&format!("jobs/{a}")).then_some(())
    });
    let run = probe.client(&["stop", &other], &mock);
    fs::remove_file(&hold).unwrap();
    client.wait().unwrap();
    owned.record();
    assert_eq!(
        (run.status.code(), run.stdout.as_str(), run.stderr.as_str()),
        (Some(0), format!("stopped {other}\n").as_str(), "")
    );
    owned.end();
}

/// A crashed Session has no process of its own, so a writer that took its conversation while its
/// restart waits is another one: `respawn` is refused and the restart goes on.
#[test]
fn respawn_refuses_a_crashed_session_whose_conversation_another_process_took() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let session = session_of(&probe, &short);
    let old = pid(&probe, &short);
    let tree = Tree::record(&probe, &short, &mut owned);
    assert!(processes::end_with(tree.worker.0, tree.worker.1, 222));
    wait_for(Duration::from_secs(8), "the crash", || {
        (probe.job(&short)["state"] == "crashed").then_some(())
    });
    ended(&tree);
    let job = probe.job(&short);
    let lock = other_writer(&probe, &session);
    let run = probe.client(&["respawn", &short], &mock);
    fs::remove_file(lock).unwrap();
    owned.record();
    assert_eq!(
        (run.status.code(), run.stdout.as_str(), run.stderr.as_str()),
        (
            Some(1),
            "",
            "This conversation is already open in another running Ryuzi session — use that one, \
             or close it and try again\n"
        )
    );
    assert_eq!(probe.job(&short), job);
    idle_session(&probe, &short, &[old]);
    owned.record();
    stop_each(&probe, &mock, &[&short]);
    owned.end();
}

/// A stop that comes during a `respawn` of its own Session waits for the new worker and ends it.
#[test]
fn a_stop_during_a_respawn_of_its_session_ends_the_new_worker() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = after_a_turn(&probe, &mock, &mut owned, "Say hello.", "unused");
    let service = service_of(&probe);
    let tree = Tree::record(&probe, &short, &mut owned);
    // The respawn waits for the held replacement, no worker of its Session in the roster.
    let hold = probe.profile.join(format!("hold-again-{short}"));
    fs::write(&hold, "").unwrap();
    assert!(processes::end_with(tree.worker.0, tree.worker.1, 222));
    wait_for(Duration::from_secs(40), "the held replacement", || {
        probe.exists(&format!("held-again-{short}")).then_some(())
    });
    owned.record();
    let start = |word: &str| {
        probe
            .command(&probe.workspace, &[word, &short], &mock)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let respawn = start("respawn");
    wait_for(Duration::from_secs(10), "the respawn to take over", || {
        probe.read("daemon/roster.json")["workers"][&short]
            .is_null()
            .then_some(())
    });
    let mut stop = start("stop");
    thread::sleep(Duration::from_millis(1_500));
    let waited = stop.try_wait().unwrap().is_none();
    fs::remove_file(&hold).unwrap();
    let said = |client: std::process::Child| {
        let run = client.wait_with_output().unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (run.status.code(), text(&run.stdout), text(&run.stderr))
    };
    let (respawn, stop) = (said(respawn), said(stop));
    owned.record();
    let done = |word: &str| (Some(0), format!("{word} {short}\n"), String::new());
    assert_eq!((respawn, stop), (done("restarted"), done("stopped")));
    assert!(waited, "the stop did not wait for the respawn");
    assert_eq!(probe.job(&short)["state"], "stopped");
    service_gone(&probe, service);
    owned.end();
}

/// Ticket f12-background-and-delegated-work/92, AC3, against bg-launch-options-piped.json
/// `combined`, `respawned`: a Session that `--bg` gave options runs with them again after a
/// respawn, after a wake and after a crash, and the next request of each shows them.
#[test]
fn a_launchs_options_count_again_after_a_respawn_a_wake_and_a_restart() {
    let recording = recorded(OPTIONS);
    let launches = recording["expected"]["launches"].as_array().unwrap();
    let expected = (launches.iter())
        .find(|launch| launch["case"] == "combined" && launch["label"] == "after")
        .unwrap();
    let probe = options::placed();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = probe.bg(&words(&expected["argv"]), &mock);
    owned.record();
    assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
    let short = short_of(&launch.stdout);
    let shown = |prompt: &str| {
        let request = options::turn(&mock, prompt, 1);
        let first = &expected["firstRequest"];
        assert_eq!(request["model"], first["model"], "{prompt}");
        assert_eq!(request["output_config"]["effort"], first["effort"]);
        let system = request["system"].to_string();
        assert!(system.contains("BLO_AGENT_INSTRUCTION"), "{prompt}");
    };
    shown("BLO_PROMPT");
    let mut last = number(&idle_session(&probe, &short, &[])["pid"]);
    let kept = probe.job(&short)["respawnFlags"].clone();
    for (how, prompt) in [
        ("respawn", "After the respawn."),
        ("wake", "After the wake."),
        ("restart", "After the restart."),
    ] {
        match how {
            "respawn" => {
                let restarted = format!("restarted {short}\n");
                probe.answers(&["respawn", &short], &mock, &restarted);
            }
            "wake" => {
                probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
                let answer =
                    probe.control(json!({"op": "wake", "short": short, "cols": 120, "rows": 40}));
                assert_eq!(answer["ok"], true, "{answer}");
            }
            _ => {
                let worker = worker_of(&probe, &short);
                assert!(processes::end(worker.0, worker.1));
            }
        }
        last = number(&idle_session(&probe, &short, &[last])["pid"]);
        owned.record();
        assert_eq!(probe.job(&short)["respawnFlags"], kept, "{how}");
        let mode = expected["respawned"]["footerMode"].as_str().unwrap();
        let mut pipe = resume::attached(&probe, &short, mode);
        resume::type_keys(&mut pipe, format!("{prompt}\r").as_bytes());
        shown(prompt);
        idle_session(&probe, &short, &[]);
    }
    owned.end();
}
