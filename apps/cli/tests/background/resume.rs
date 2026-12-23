//! `--bg --resume <session-id> [prompt]` (ticket f12-background-and-delegated-work/66) at seams
//! AS4 and AS5, against tests/fixtures/background/bg-resume.json with Ryuzi's name (ADR 0001,
//! ADR 0003): a conversation no process holds goes on under its own id, a busy or partly named
//! one is copied, and history never reaches another Provider without consent.
//!
//! The recorded prose the screen's reader gets (the block and the notes) is compared word for
//! word. Each test has its own profile, so its own service, and ends every process that profile
//! records.

use super::*;
use common::json::Json;

const RESUME: &str = include_str!("../../../../tests/fixtures/background/bg-resume.json");
const OTHER_KEY: &str = "sk-p09-openai-mock-not-a-real-key";
const OTHER_MODEL: &str = "openai::gpt-mock";
const QUESTION: &str = "Send conversation history to anthropic?";

/// The recording's mock: `replies` answer the successive Turns of the main Model, and every
/// other request gets the label reply.
fn replying(probe: &Probe, replies: &[&str]) -> MockProvider {
    let plans: Vec<String> = replies.iter().map(|text| format!("reply:{text}")).collect();
    let mut args = vec!["--target-model", MAIN_MODEL, "--reply", "Probe greeting"];
    for plan in &plans {
        args.extend(["--respond", plan.as_str()]);
    }
    MockProvider::start_with(probe.dirs.harness(), &args)
}

/// The Session ids that have a journal in the profile.
fn journals(probe: &Probe) -> Vec<String> {
    let mut ids: Vec<String> = (fs::read_dir(probe.profile.join("projects")).into_iter())
        .flatten()
        .flatten()
        .flat_map(|project| fs::read_dir(project.path()).into_iter().flatten().flatten())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_suffix(".jsonl").map(str::to_owned)
        })
        .collect();
    ids.sort();
    ids
}

/// Runs the print Client `command` and returns the id of the one Session it made.
fn printed_by(probe: &Probe, command: Command) -> String {
    let before = journals(probe);
    let run = run(command);
    assert_eq!(
        (run.status.code(), run.stdout.as_str()),
        (Some(0), "First reply from the mock.\n"),
        "{}",
        run.stderr
    );
    let made: Vec<String> = (journals(probe).into_iter())
        .filter(|id| !before.contains(id))
        .collect();
    assert_eq!(made.len(), 1, "{made:?}");
    made[0].clone()
}

/// `{S}`: the conversation a print-mode run made and left, with no process holding it
/// (bg-resume.json `conditions[2]`).
fn printed_conversation(probe: &Probe, mock: &MockProvider) -> String {
    printed_by(
        probe,
        probe.command(&probe.workspace, &["-p", "First prompt."], mock),
    )
}

/// Every request the mock has logged, in order.
fn requests(mock: &MockProvider) -> Vec<Json> {
    (mock.log().into_iter())
        .filter(|record| record["type"].str() == "request")
        .collect()
}

/// How many requests carry `text`: the Turns and every helper request alike.
fn carrying(mock: &MockProvider, text: &str) -> usize {
    (requests(mock).iter())
        .filter(|request| request["bodyUtf8"].str().contains(text))
        .count()
}

/// What the Turn's request whose prompt is `prompt` holds of the conversation, once it reached
/// the mock.
fn turn(mock: &MockProvider, prompt: &str) -> Vec<(String, String)> {
    wait_for(Duration::from_secs(60), prompt, || {
        (main_requests(mock).iter())
            .find(|body| body["messages"].is_array() && last_user_text(body) == prompt)
            .map(conversation)
    })
}

/// What a Messages request holds of the conversation: each user and assistant message's role and
/// its last text.
fn conversation(body: &Value) -> Vec<(String, String)> {
    (body["messages"].as_array().unwrap().iter())
        .filter_map(|message| {
            let role = message["role"].as_str()?;
            let text = match &message["content"] {
                Value::String(text) => text.clone(),
                content => (content.as_array()?.iter())
                    .rev()
                    .find_map(|block| block["text"].as_str())?
                    .to_owned(),
            };
            matches!(role, "user" | "assistant").then(|| (role.to_owned(), text))
        })
        .collect()
}

/// The copied history of the printed conversation, then `prompt`.
fn history_then(prompt: &str) -> Vec<(String, String)> {
    [
        ("user", "First prompt."),
        ("assistant", "First reply from the mock."),
        ("user", prompt),
    ]
    .map(|(role, text)| (role.to_owned(), text.to_owned()))
    .to_vec()
}

/// The arguments of the Session's process of the registration `record`, after its program.
fn session_arguments(record: &Value) -> String {
    let pid = number(&record["pid"]) as u32;
    let line = processes::command_line(pid, processes::started(pid).unwrap()).unwrap();
    let after = match line.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"').map(|(_, rest)| rest),
        None => line.split_once(' ').map(|(_, rest)| rest),
    };
    after.unwrap_or_default().trim().to_owned()
}

/// Checks that `recorded` is the reference's block for `short` as the padding rule makes it,
/// `short` written where the recording names it.
fn assert_recorded_block(recorded: &Value, short: &str, note: Option<&str>) {
    let built = block("claude", "0c12c12c", note).replace("0c12c12c", short);
    assert_eq!(recorded.as_str().unwrap(), built);
}

/// A recorded text with its placeholders filled and the reference's name written as Ryuzi's.
fn filled(text: &Value, values: &[(&str, &str)]) -> String {
    let mut text = ryuzi(text);
    for (name, value) in values {
        text = text.replace(name, value);
    }
    text
}

/// What `agents <args>` lists.
fn listing(probe: &Probe, args: &[&str], mock: &MockProvider) -> Vec<Value> {
    let run = probe.client(args, mock);
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    serde_json::from_str(&run.stdout).unwrap()
}

/// The `agents --json` entry of the job `short`.
fn listed_entry(probe: &Probe, short: &str, mock: &MockProvider) -> Value {
    let entries = listing(probe, &["agents", "--json"], mock);
    (entries.iter())
        .find(|entry| entry["id"] == short)
        .unwrap_or_else(|| panic!("no entry of {short} in {entries:?}"))
        .clone()
}

/// Waits until the Session of `short` has registered as idle.
fn idle(probe: &Probe, short: &str) -> Value {
    wait_for(Duration::from_secs(60), "an idle Session", || {
        (probe.session(short)).filter(|record| record["status"] == "idle")
    })
}

/// Waits until the Session `short`'s screen holds `text`.
fn shows(probe: &Probe, short: &str, text: &str) {
    wait_for(Duration::from_secs(60), text, || {
        text_of(&probe.screen_output(short))
            .contains(text)
            .then_some(())
    })
}

/// Attaches a Client of 120x40 to the Session `short`, waits until its screen, drawn again at
/// that size, holds `drawn` and is quiet, and returns the connection. A dialog drops a key that
/// comes with a resize, so nothing is typed before.
fn attached(probe: &Probe, short: &str, drawn: &str) -> fs::File {
    let before = settled_output(probe, short).len();
    let (answer, pipe) =
        probe.control_open(json!({"op": "attach", "short": short, "cols": 120, "rows": 40}));
    assert_eq!(answer["ok"], true, "{answer}");
    wait_for(Duration::from_secs(30), drawn, || {
        let text = text_of(probe.screen_output(short).get(before..)?);
        text.contains(drawn).then_some(())
    });
    settled_output(probe, short);
    pipe
}

/// Types `keys` into the Session through the attached Client's `pipe`.
fn type_keys(pipe: &mut fs::File, keys: &[u8]) {
    let mut frame = vec![b'i'];
    frame.extend((keys.len() as u32).to_le_bytes());
    frame.extend(keys);
    pipe.write_all(&frame).unwrap();
}

/// Answers Yes at the transfer question, whose focus starts at No, as a person types: a key,
/// then the next once the screen is drawn again.
fn accept(probe: &Probe, short: &str, pipe: &mut fs::File) {
    type_keys(pipe, b"\x1b[A");
    settled_output(probe, short);
    type_keys(pipe, b"\r");
}

/// The note of a copy that `recorded` gives, with `original` and `copy` in place.
fn note(recorded: &Value, original: &str, copy: &str) -> String {
    filled(recorded, &[("{S8}", original), ("{copy}", copy)])
}

/// AC1 against `expected.idle`: a conversation that no process holds goes on under its own id,
/// as a background Session with the first 8 characters of it as its short id, which waits for a
/// prompt. Its journal does not change and nothing is sent.
#[test]
fn a_resumed_free_conversation_keeps_its_id_and_waits_without_a_request() {
    let fixture = recorded(RESUME);
    let expected = &fixture["expected"]["idle"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    let journal = probe.journal(&s).unwrap();
    let sent = carrying(&mock, "First prompt.");

    let run = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_recorded_block(&expected["stdoutUtf8"], "{S8}", Some(IDLE));
    assert_eq!(run.stdout, block("ryuzi", s8, Some(IDLE)));
    assert_eq!(run.stderr, ryuzi(&expected["stderrUtf8"]));

    let registration = registered(&probe, s8);
    owned.record();
    assert_eq!(registration["sessionId"], s.as_str());
    assert_eq!(registration["name"], s8);
    // `sessionProcess`: `claude.exe --resume {S}`.
    assert_eq!(session_arguments(&registration), format!("--resume {s}"));
    idle(&probe, s8);
    let job = probe.job(s8);
    for (member, value) in [
        ("state", json!("working")),
        ("detail", json!(IDLE)),
        ("intent", json!("")),
        ("sessionId", json!(s)),
        ("resumeSessionId", json!(s)),
        ("name", Value::Null),
    ] {
        assert_eq!(job[member], value, "{member}: {job}");
    }
    let listed = listed_entry(&probe, s8, &mock);
    let recorded_entry = entry(
        &expected["agentsJson"],
        &[
            ("{sessionPid}", registration["pid"].clone()),
            ("{S8}", json!(s8)),
            ("{S}", json!(s)),
        ],
    );
    for (member, value) in recorded_entry.as_object().unwrap() {
        assert_eq!(&listed[member], value, "{member}: {listed}");
    }

    // The shell shows the conversation it goes on with, and asks nothing.
    let screen = text_of(&settled_output(&probe, s8));
    assert!(screen.contains("First reply from the mock."), "{screen:?}");
    assert!(!screen.contains("Send conversation history"), "{screen:?}");
    assert_eq!(probe.journal(&s).unwrap(), journal);
    assert_eq!(journals(&probe), std::slice::from_ref(&s));
    assert_eq!(carrying(&mock, "First prompt."), sent, "a request was sent");
    owned.end();
}

/// AC2 against `expected.running`, `runningWithPrompt` and `partialId`: while the conversation
/// runs in the background, and by a partial id, `--bg --resume` starts a copy with a new id and
/// says so on stderr. The copy holds the history; its journal is written with its first Turn and
/// not before; the original keeps running, unchanged.
#[test]
fn a_busy_or_partly_named_conversation_is_copied() {
    let fixture = recorded(RESUME);
    let expected = &fixture["expected"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(
        &probe,
        &["First reply from the mock.", "Second reply from the mock."],
    );
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    let journal = probe.journal(&s).unwrap();
    let sent = carrying(&mock, "First prompt.");
    let first = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(short_of(&first.stdout), s8, "{}", first.stderr);
    let original = idle(&probe, s8);
    owned.record();

    // `running`: the same command again.
    let running = &expected["running"];
    let run = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    assert_ne!(copy, s8);
    assert_recorded_block(&running["stdoutUtf8"], "{copy}", Some(IDLE));
    assert_eq!(run.stdout, block("ryuzi", &copy, Some(IDLE)));
    assert_eq!(run.stderr, note(&running["stderrUtf8"], s8, &copy));
    let registration = idle(&probe, &copy);
    owned.record();
    let c = registration["sessionId"].as_str().unwrap().to_owned();
    assert!(is_uuid(&c) && c.starts_with(&copy) && c != s, "{c}");
    assert_eq!(registration["name"], copy.as_str());
    // `sessionProcess`: `claude.exe --session-id {C} --fork-session --resume {S}`.
    assert_eq!(
        session_arguments(&registration),
        format!("--session-id {c} --fork-session --resume {s}")
    );
    let listed = listed_entry(&probe, &copy, &mock);
    let recorded_entry = entry(
        &running["agentsJson"],
        &[("{copy}", json!(copy)), ("{C}", json!(c))],
    );
    for (member, value) in recorded_entry.as_object().unwrap() {
        assert_eq!(&listed[member], value, "{member}: {listed}");
    }
    shows(&probe, &copy, "First reply from the mock.");
    settled_output(&probe, &copy);
    assert!(probe.journal(&c).is_none(), "written without a Turn");
    assert_eq!(probe.journal(&s).unwrap(), journal);
    assert_eq!(carrying(&mock, "First prompt."), sent, "a request was sent");
    probe.answers(&["stop", &copy], &mock, &format!("stopped {copy}\n"));
    assert!(probe.journal(&c).is_none(), "written by its stop");

    // `runningWithPrompt`: the copy sends the history and the prompt under its own id.
    let with_prompt = &expected["runningWithPrompt"];
    let prompt = "Follow-up while running.";
    let run = probe.bg(&["--bg", "--resume", &s, prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let second = short_of(&run.stdout);
    assert_recorded_block(&with_prompt["stdoutUtf8"], "{copy}", None);
    assert_eq!(run.stdout, block("ryuzi", &second, None));
    assert_eq!(run.stderr, note(&with_prompt["stderrUtf8"], s8, &second));
    let registration = registered(&probe, &second);
    owned.record();
    let d = registration["sessionId"].as_str().unwrap().to_owned();
    assert!(d.starts_with(&second) && d != s && d != c, "{d}");
    assert_eq!(
        session_arguments(&registration),
        format!("--session-id {d} --fork-session --resume {s} \"{prompt}\"")
    );
    assert_eq!(turn(&mock, prompt), history_then(prompt));
    let copied = wait_for(Duration::from_secs(20), "the copy's journal", || {
        probe
            .journal(&d)
            .filter(|text| text.contains("Second reply from the mock."))
    });
    for text in ["First prompt.", "First reply from the mock.", prompt] {
        assert!(copied.contains(text), "{text}: {copied}");
    }
    assert_eq!(probe.journal(&s).unwrap(), journal);

    // `partialId`: the original still running, its short id names no conversation by itself.
    let partial = &expected["partialId"];
    let run = probe.bg(&["--bg", "--resume", s8], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let third = short_of(&run.stdout);
    assert_recorded_block(&partial["stdoutUtf8"], "{copy}", Some(IDLE));
    assert_eq!(run.stdout, block("ryuzi", &third, Some(IDLE)));
    assert_eq!(
        run.stderr,
        note(&partial["stderrUtf8"], s8, &third),
        "the unresolved note"
    );
    let registration = registered(&probe, &third);
    owned.record();
    let e = registration["sessionId"].as_str().unwrap().to_owned();
    assert!(e.starts_with(&third), "{e}");
    // `sessionProcess`: `claude.exe --session-id {C} --fork-session --resume {S8}`.
    assert_eq!(
        session_arguments(&registration),
        format!("--session-id {e} --fork-session --resume {s8}")
    );
    // The copy waits at the session picker, searching for the text, with no status yet.
    shows(&probe, &third, "No sessions match");
    let listed = listed_entry(&probe, &third, &mock);
    assert!(listed.get("status").is_none(), "{listed}");
    let recorded_entry = entry(
        &partial["agentsJson"],
        &[("{copy}", json!(third)), ("{C}", json!(e))],
    );
    for (member, value) in recorded_entry.as_object().unwrap() {
        // The recording's `note` explains the missing status; it is no listed member.
        if member != "note" {
            assert_eq!(&listed[member], value, "{member}: {listed}");
        }
    }
    assert!(probe.journal(&e).is_none());

    // The original: the same process, idle, its journal as it was.
    let now = probe.session(s8).unwrap();
    for member in ["pid", "startedAt", "sessionId", "status"] {
        assert_eq!(now[member], original[member], "{member}");
    }
    assert_eq!(probe.journal(&s).unwrap(), journal);
    let mut kept = vec![s.clone(), d];
    kept.sort();
    assert_eq!(journals(&probe), kept);
    owned.end();
}

/// The picker a partial id leaves the copy at: the conversation picked there is copied into the
/// copy's id, and the prompt of the launch is its first Turn (chunk-sk23fbq3.js, the search of a
/// `--resume` value that is no id).
#[test]
fn the_conversation_picked_for_a_partial_id_is_copied() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(
        &probe,
        &["First reply from the mock.", "Second reply from the mock."],
    );
    let first = probe.bg(&["--bg", "First prompt."], &mock);
    owned.record();
    let s8 = short_of(&first.stdout);
    registered(&probe, &s8);
    let s = session_of(&probe, &s8);
    wait_for(Duration::from_secs(60), "the first reply", || {
        probe
            .journal(&s)
            .filter(|text| text.contains("First reply from the mock."))
    });
    idle(&probe, &s8);
    let journal = probe.journal(&s).unwrap();

    let prompt = "Follow-up after picking.";
    // The search leaves out the spaces around the text, as the reference trims it.
    let run = probe.bg(&["--bg", "--resume", &format!(" {s8} "), prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    let c = registered(&probe, &copy)["sessionId"]
        .as_str()
        .unwrap()
        .to_owned();
    owned.record();
    shows(&probe, &copy, "No sessions match");
    let mut client = attached(&probe, &copy, "No sessions match");
    assert!(probe.journal(&c).is_none());
    assert_eq!(
        carrying(&mock, prompt),
        0,
        "sent before a conversation was picked"
    );
    // Erase the search, leave its field and pick the one listed conversation.
    let mut keys = vec![0x7f; s8.len()];
    keys.extend(b"\r\r");
    type_keys(&mut client, &keys);
    assert_eq!(turn(&mock, prompt), history_then(prompt));
    wait_for(Duration::from_secs(20), "the copy's journal", || {
        probe
            .journal(&c)
            .filter(|text| text.contains("Second reply from the mock."))
    });
    idle(&probe, &copy);
    assert_eq!(probe.journal(&s).unwrap(), journal);
    drop(client);
    owned.end();
}

/// Leaving the copy's picker ends its Session's process with the status 1 (chunk-bskk86gb.js
/// `Mo`), which the service takes for a crash. The value names no conversation's journal, so there
/// is nothing to start the copy from again: it is given up once the restart is due, and no second
/// picker opens (chunk-dmyq58fg.js `doSpawn`, `source session ... not found`; not measured).
#[test]
fn a_copy_whose_picker_was_left_is_given_up_when_its_restart_is_due() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    let sent = requests(&mock).len();
    let prompt = "Follow-up after picking.";
    let run = probe.bg(&["--bg", "--resume", s8, prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    registered(&probe, &copy);
    shows(&probe, &copy, "No sessions match");
    let mut client = attached(&probe, &copy, "No sessions match");
    let tree = Tree::record(&probe, &copy, &mut owned);
    // Erase the search, leave its field and leave the picker.
    for key in [vec![0x7f; s8.len()], b"\x1b".to_vec(), b"\x1b".to_vec()] {
        type_keys(&mut client, &key);
        settled_output(&probe, &copy);
    }
    let state = |job: &Value| (job["state"].clone(), job["detail"].clone());
    wait_for(Duration::from_secs(20), "the crash", || {
        (state(&probe.job(&copy)) == (json!("crashed"), json!("exit 1; respawning"))).then_some(())
    });
    tree.gone();
    let job = wait_for(Duration::from_secs(40), "the end of the restart", || {
        Some(probe.job(&copy)).filter(|job| job["state"] != "crashed")
    });
    owned.record();
    let why = format!("source session {s8} not found");
    assert_eq!(state(&job), (json!("failed"), json!(why)));
    assert!(probe.read("daemon/roster.json")["workers"][&copy].is_null());
    drop(client);
    assert_eq!(
        requests(&mock).len(),
        sent,
        "leaving the picker sends nothing"
    );
    owned.end();
}

/// A Session is named by the prompt of the launch that started it, not by its job's first task,
/// and a restart after a crash keeps that name (chunk-06334fgv.js `bn`, `seed`, with
/// chunk-dmyq58fg.js `ve`, `CLAUDE_CODE_SESSION_NAME`; bg-resume.json `expected.afterStop.result`
/// has the name of a job that had no task before).
#[test]
fn a_conversation_that_goes_on_is_named_by_its_new_prompt_also_after_a_crash() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(
        &probe,
        &["First reply from the mock.", "Second reply from the mock."],
    );
    let first = probe.bg(&["--bg", "First prompt."], &mock);
    owned.record();
    let short = short_of(&first.stdout);
    assert_eq!(registered(&probe, &short)["name"], "First prompt.");
    idle(&probe, &short);
    let s = session_of(&probe, &short);
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));

    let prompt = "Follow-up under a new name.";
    let run = probe.bg(&["--bg", "--resume", &s, prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_eq!(short_of(&run.stdout), short);
    assert_eq!(registered(&probe, &short)["name"], prompt);
    assert_eq!(turn(&mock, prompt), history_then(prompt));
    let before = idle(&probe, &short)["pid"].clone();
    let tree = Tree::record(&probe, &short, &mut owned);
    assert!(processes::end_with(tree.worker.0, tree.worker.1, 0xC0DE));
    tree.gone();
    let restarted = wait_for(Duration::from_secs(40), "the restarted Session", || {
        let entries = fs::read_dir(probe.profile.join("sessions")).ok()?;
        (entries.flatten())
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .find(|record| {
                record["jobId"] == short.as_str()
                    && record["status"] == "idle"
                    && record["pid"] != before
            })
    });
    owned.record();
    assert_eq!(restarted["name"], prompt);
    owned.end();
}

/// chunk-sk23fbq3.js: a `--resume` value that is one conversation's title resumes that
/// conversation, so the background copy holds it without a picker.
#[test]
fn a_title_is_copied_into_a_new_session() {
    let fixture = recorded(RESUME);
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(
        &probe,
        &["First reply from the mock.", "Second reply from the mock."],
    );
    let s = printed_by(
        &probe,
        probe.command(
            &probe.workspace,
            &["-p", "-n", "Named one", "First prompt."],
            &mock,
        ),
    );
    let journal = probe.journal(&s).unwrap();
    let prompt = "Follow-up by name.";
    let run = probe.bg(&["--bg", "--resume", "Named one", prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    assert_eq!(
        run.stderr,
        STARTING.to_owned()
            + &note(
                &fixture["expected"]["partialId"]["stderrUtf8"],
                &s[..8],
                &copy
            )
    );
    let registration = registered(&probe, &copy);
    owned.record();
    let c = registration["sessionId"].as_str().unwrap().to_owned();
    assert_eq!(turn(&mock, prompt), history_then(prompt));
    wait_for(Duration::from_secs(20), "the copy's journal", || {
        probe
            .journal(&c)
            .filter(|text| text.contains("Second reply from the mock."))
    });
    assert_eq!(probe.journal(&s).unwrap(), journal);
    owned.end();
}

/// One writer per Session (ADR 0010, the spec's one-writer rule): a conversation that a live
/// process holds outside the background service, by its registration or by its journal's lock,
/// is copied with the note of chunk-06334fgv.js `Rn` and never written.
#[test]
fn a_conversation_another_process_holds_is_copied_not_written() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    let journal = probe.journal(&s).unwrap();
    let elsewhere = |copy: &str| {
        format!(
            "note: session {s8} is open in another Ryuzi process, so this started a copy as \
             {copy}. The original conversation is unchanged.\n"
        )
    };

    // An interactive Session's registration, for which the mock's live process stands.
    let sessions = probe.profile.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let held = sessions.join(format!("{}.json", mock.pid()));
    let record =
        json!({"sessionId": s, "kind": "interactive", "cwd": probe.workspace, "startedAt": 1});
    fs::write(&held, record.to_string()).unwrap();
    let run = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    assert_ne!(copy, s8);
    assert_eq!(run.stderr, STARTING.to_owned() + &elsewhere(&copy));
    registered(&probe, &copy);
    owned.record();
    fs::remove_file(held).unwrap();

    // A writer's lock alone, as a print run holds it.
    let projects = fs::read_dir(probe.profile.join("projects")).unwrap();
    let path = (projects.flatten())
        .map(|project| project.path().join(format!("{s}.jsonl")))
        .find(|path| path.is_file())
        .unwrap();
    let pid = std::process::id();
    let owner = json!({"pid": pid, "started": processes::started(pid), "nonce": "another"});
    let lock = path.with_extension("lock");
    fs::write(&lock, owner.to_string()).unwrap();
    let run = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let second = short_of(&run.stdout);
    assert_ne!(second, s8);
    assert_eq!(run.stderr, elsewhere(&second));
    registered(&probe, &second);
    owned.record();
    assert_eq!(fs::read_to_string(&lock).unwrap(), owner.to_string());
    assert_eq!(probe.journal(&s).unwrap(), journal);
    assert!(!probe.exists(&format!("jobs/{s8}")));
    owned.end();
}

/// AC3 against `expected.afterStop` and `agentsJsonOrder`: after `stop`, the same id goes on in
/// the same job, which keeps its creation time; the Turn joins the journal and a new process
/// registers, so the Session sorts last.
#[test]
fn a_stopped_conversation_goes_on_in_its_job() {
    let fixture = recorded(RESUME);
    let expected = &fixture["expected"]["afterStop"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(
        &probe,
        &["First reply from the mock.", "Third reply from the mock."],
    );
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    let before = idle(&probe, s8);
    // A second Session keeps the service up and sorts before the resumed one.
    let other = short_of(&probe.bg(&["--bg"], &mock).stdout);
    registered(&probe, &other);
    owned.record();
    probe.answers(&["stop", s8], &mock, &format!("stopped {s8}\n"));
    let stopped = probe.job(s8);
    assert_eq!(stopped["state"], "stopped");
    let journal = probe.journal(&s).unwrap();
    // Without a prompt it goes on in its job and waits for one.
    let run = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_eq!(run.stdout, block("ryuzi", s8, Some(IDLE)));
    assert_eq!(run.stderr, "");
    idle(&probe, s8);
    owned.record();
    let job = probe.job(s8);
    assert_eq!(job["createdAt"], stopped["createdAt"]);
    assert_eq!(
        (&job["state"], &job["detail"]),
        (&json!("working"), &json!(IDLE))
    );
    probe.answers(&["stop", s8], &mock, &format!("stopped {s8}\n"));
    let stopped = probe.job(s8);
    assert_eq!(probe.journal(&s).unwrap(), journal);

    let prompt = "Follow-up after stop.";
    let run = probe.bg(&["--bg", "--resume", &s, prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_recorded_block(&expected["stdoutUtf8"], "{S8}", None);
    assert_eq!(run.stdout, block("ryuzi", s8, None));
    assert_eq!(run.stderr, ryuzi(&expected["stderrUtf8"]));
    let registration = registered(&probe, s8);
    owned.record();
    assert_ne!(registration["pid"], before["pid"]);
    assert!(number(&registration["startedAt"]) > number(&before["startedAt"]));
    assert_eq!(registration["sessionId"], s.as_str());
    assert_eq!(registration["name"], prompt);
    // The reference names its transcript's path where Ryuzi names the id, as a woken Session
    // does (ticket 18).
    assert_eq!(
        session_arguments(&registration),
        format!("--resume {s} -- \"{prompt}\"")
    );
    assert_eq!(turn(&mock, prompt), history_then(prompt));
    let appended = wait_for(Duration::from_secs(20), "the appended Turn", || {
        probe
            .journal(&s)
            .filter(|text| text.contains("Third reply from the mock."))
    });
    assert!(appended.starts_with(&journal), "{appended}");
    idle(&probe, s8);
    let job = probe.job(s8);
    for member in ["createdAt", "sessionId", "resumeSessionId", "cwd", "intent"] {
        assert_eq!(job[member], stopped[member], "{member}");
    }
    assert_eq!(
        (&job["state"], &job["tempo"], &job["detail"]),
        (&json!("working"), &json!("active"), &json!(prompt))
    );
    let entries = listing(&probe, &["agents", "--json", "--all"], &mock);
    let ids: Vec<&str> = entries.iter().filter_map(|e| e["id"].as_str()).collect();
    assert_eq!(ids, [other.as_str(), s8], "{entries:?}");
    let listed = &entries[1];
    for (member, value) in [
        ("pid", registration["pid"].clone()),
        ("startedAt", registration["startedAt"].clone()),
        ("sessionId", json!(s)),
        ("name", json!(prompt)),
        ("status", json!("idle")),
        ("state", json!("working")),
    ] {
        assert_eq!(listed[member], value, "{member}: {listed}");
    }

    owned.end();
}

/// One writer per Session (ADR 0089): a running conversation's job gets no second worker, as
/// two launches that both read it free at once would ask.
#[test]
fn a_running_conversation_gets_no_second_worker() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    idle(&probe, s8);
    let worker = worker_of(&probe, s8);
    let job = probe.job(s8);
    let answer = probe.control(json!({"op": "dispatch", "d": {
        "proto": 1, "short": s8, "sessionId": s, "cwd": probe.workspace, "prompt": null,
        "options": [], "createdAt": 1, "source": "shell", "resume": {"from": s, "fork": false},
    }}));
    owned.record();
    assert_eq!(answer["ok"], false, "{answer}");
    assert_eq!(answer["code"], "ETAKEN", "{answer}");
    assert_eq!(worker_of(&probe, s8), worker);
    assert_eq!(probe.job(s8), job);
    owned.end();
}

/// A job that cannot take its conversation again is left as it is: the service trusts the job's
/// own folder anew (ADR 0089), a worker that does not start gives the job back, and a record
/// that cannot be read is not written over but makes a copy (chunk-06334fgv.js `unreadable`).
#[test]
fn a_job_that_cannot_take_its_conversation_again_is_left_as_it_is() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    idle(&probe, s8);
    probe.answers(&["stop", s8], &mock, &format!("stopped {s8}\n"));
    let stopped = probe.job(s8);
    let path = probe.profile.join("jobs").join(s8).join("state.json");

    let untrusted = probe.dirs.harness().join("untrusted");
    fs::create_dir_all(&untrusted).unwrap();
    // A file is no folder a worker can start in; it lies in the trusted Workspace.
    let no_folder = probe.workspace.join("no-folder");
    fs::write(&no_folder, "").unwrap();
    let names_the_folder = not_trusted(&untrusted);
    for (folder, refusal) in [
        (untrusted, names_the_folder.as_str()),
        (no_folder, "its worker didn't start"),
    ] {
        let mut job = stopped.clone();
        job["cwd"] = json!(folder);
        fs::write(&path, job.to_string()).unwrap();
        let run = probe.bg(&["--bg", "--resume", &s], &mock);
        owned.record();
        assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
        assert!(run.stderr.contains(refusal), "{}", run.stderr);
        assert_eq!(probe.job(s8), job);
        assert!(probe.read("daemon/roster.json")["workers"][s8].is_null());
    }

    fs::write(&path, "{").unwrap();
    let run = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    assert_ne!(copy, s8);
    let note = format!(
        "note: could not read the saved state of background session {s8}, so this started a copy \
         as {copy}.\n"
    );
    assert!(run.stderr.ends_with(&note), "{}", run.stderr);
    registered(&probe, &copy);
    owned.record();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{");
    owned.end();
}

/// A Session stopped before its first Turn has no conversation to go on with, so it starts anew
/// under its own id in the same job, with the prompt of the command, or else with the one it was
/// started with and never sent (chunk-jf5bp8cv.js `Aqi`: no `--resume` without a transcript, and
/// the job's intent as the prompt).
#[test]
fn a_session_stopped_before_its_first_turn_starts_anew_under_its_id() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(
        &probe,
        &["First reply from the mock.", "Second reply from the mock."],
    );
    let s8 = short_of(&probe.bg(&["--bg"], &mock).stdout);
    owned.record();
    idle(&probe, &s8);
    let s = session_of(&probe, &s8);
    probe.answers(&["stop", &s8], &mock, &format!("stopped {s8}\n"));
    let stopped = probe.job(&s8);
    assert!(probe.journal(&s).is_none());

    let prompt = "First prompt after a stop.";
    let run = probe.bg(&["--bg", "--resume", &s, prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_eq!(run.stdout, block("ryuzi", &s8, None));
    let registration = registered(&probe, &s8);
    owned.record();
    assert_eq!(
        session_arguments(&registration),
        format!("--session-id {s} \"{prompt}\"")
    );
    assert_eq!(
        turn(&mock, prompt),
        [("user".to_owned(), prompt.to_owned())]
    );
    wait_for(Duration::from_secs(20), "the first Turn", || {
        probe
            .journal(&s)
            .filter(|text| text.contains("First reply from the mock."))
    });
    let job = probe.job(&s8);
    assert_eq!(job["createdAt"], stopped["createdAt"]);
    assert_eq!(
        (&job["state"], &job["detail"]),
        (&json!("working"), &json!(prompt))
    );

    // A prompt that a stop kept from being sent.
    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let short = &id[..8];
    let unsent = "Say hello.";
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
    assert_eq!(carrying(&mock, unsent), 0);
    let run = probe.bg(&["--bg", "--resume", id], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_eq!(run.stdout, block("ryuzi", short, Some(IDLE)));
    assert_eq!(
        turn(&mock, unsent),
        [("user".to_owned(), unsent.to_owned())]
    );
    owned.end();
}

/// A Session the agent view dispatched and that a stop ended before its first Turn starts anew
/// with the options its job keeps, also when its worker crashes then. The service takes such
/// options from the view and from the job, never from a request that is not the view's.
#[test]
fn a_dispatched_session_started_anew_keeps_the_views_options() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    // The service starts with a Session of its own.
    let seed = short_of(&probe.bg(&["--bg"], &mock).stdout);
    owned.record();
    idle(&probe, &seed);

    let id = "0c12c12c-1111-4222-8333-c12c12c00068";
    let short = &id[..8];
    let unsent = "Say hello.";
    let dispatch = |source: &str| {
        probe.control(json!({"op": "dispatch", "d": {
            "proto": 1, "short": short, "sessionId": id, "cwd": probe.workspace, "prompt": unsent,
            "options": ["--dispatched", "--permission-mode", "plan"], "createdAt": 1,
            "source": source,
        }}))
    };
    let hold = probe.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    let refused = dispatch("shell");
    owned.record();
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(refused["code"], "EPROTO", "{refused}");
    assert!(!probe.exists(&format!("jobs/{short}")));

    let answer = dispatch("fleet");
    owned.record();
    assert_eq!(answer["ok"], true, "{answer}");
    probe.answers(
        &["stop", short],
        &mock,
        &format!(
            "stopped {short}
"
        ),
    );
    let run = probe.bg(&["--bg", "--resume", id], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let worker = worker_of(&probe, short);
    assert!(processes::end_with(worker.0, worker.1, 222));
    fs::remove_file(hold).unwrap();
    let registration = registered(&probe, short);
    owned.record();
    assert_ne!(worker_of(&probe, short), worker);
    assert_eq!(
        session_arguments(&registration),
        format!("--session-id {id} --dispatched --permission-mode plan -- \"{unsent}\"")
    );
    assert_eq!(
        turn(&mock, unsent),
        [("user".to_owned(), unsent.to_owned())]
    );
    owned.end();
}

/// The refusal of a launch in `folder`, which is not trusted (bg-launch-piped.json
/// `negativePaths[2]`).
fn not_trusted(folder: &Path) -> String {
    ryuzi(&fixture()["negativePaths"][2]["stderrUtf8"]).replace("{ws2}", &folder.to_string_lossy())
}

/// The folder that must be trusted is the one the conversation goes on in: its job's
/// (chunk-06334fgv.js `sRc` and `Pn`), not the one the command runs in.
#[test]
fn a_stopped_conversation_goes_on_from_a_folder_that_is_not_trusted() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    let untrusted = probe.dirs.harness().join("ws2");
    fs::create_dir(&untrusted).unwrap();
    let elsewhere = |args: &[&str]| run(probe.command(&untrusted, args, &mock));

    // Without a job it would go on in the command's own folder.
    let refused = elsewhere(&["--bg", "--resume", &s]);
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(refused.stderr, not_trusted(&untrusted));
    assert!(!probe.exists(&format!("jobs/{s8}")));

    probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    idle(&probe, s8);
    probe.answers(&["stop", s8], &mock, &format!("stopped {s8}\n"));
    let run = elsewhere(&["--bg", "--resume", &s]);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_eq!(run.stdout, block("ryuzi", s8, Some(IDLE)));
    let registration = idle(&probe, s8);
    owned.record();
    assert_eq!(registration["cwd"], json!(probe.workspace));
    owned.end();
}

/// `--fork-session` asks for the copy, so a conversation nothing holds is copied too, and no note
/// explains it (chunk-06334fgv.js `Cn`, `plain`).
#[test]
fn a_fork_of_a_free_conversation_is_copied_without_a_note() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(
        &probe,
        &["First reply from the mock.", "Second reply from the mock."],
    );
    let s = printed_conversation(&probe, &mock);
    let journal = probe.journal(&s).unwrap();
    let prompt = "Follow-up in a fork.";
    let run = probe.bg(&["--bg", "--resume", &s, "--fork-session", prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    assert_ne!(copy, s[..8]);
    assert_eq!(run.stdout, block("ryuzi", &copy, None));
    assert_eq!(run.stderr, STARTING);
    let registration = registered(&probe, &copy);
    owned.record();
    let c = registration["sessionId"].as_str().unwrap();
    assert_eq!(
        session_arguments(&registration),
        format!("--session-id {c} --fork-session --resume {s} \"{prompt}\"")
    );
    assert_eq!(turn(&mock, prompt), history_then(prompt));
    assert_eq!(probe.journal(&s).unwrap(), journal);
    owned.end();
}

/// A job's folder without a record, as a service that ended while it started the job leaves it,
/// is no job (chunk-06334fgv.js `Dn`): the conversation goes on in it.
#[test]
fn a_job_folder_without_a_record_does_not_hold_the_conversation() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    fs::create_dir_all(probe.profile.join("jobs").join(s8)).unwrap();
    let run = probe.bg(&["--bg", "--resume", &s], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_eq!(run.stdout, block("ryuzi", s8, Some(IDLE)));
    idle(&probe, s8);
    owned.record();
    assert_eq!(probe.job(s8)["sessionId"], s.as_str());
    owned.end();
}

/// A Client that ends before the service's acknowledgement leaves a stopped conversation's job
/// and journal as they were, and nothing is sent.
#[test]
fn an_unacknowledged_resume_gives_the_job_back() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    let journal = probe.journal(&s).unwrap();
    // The service holds each acknowledgement while `release` is missing.
    let release = probe.profile.join("release");
    fs::write(&release, "").unwrap();
    let held = |args: &[&str]| {
        let mut command = probe.command(&probe.workspace, args, &mock);
        command.env("RYUZI_TEST_DAEMON_FAULT", "before-ack");
        command
    };
    let first = run(held(&["--bg", "--resume", &s]));
    owned.record();
    assert_eq!(first.status.code(), Some(0), "{}", first.stderr);
    idle(&probe, s8);
    // Another Session keeps this service up.
    assert!(run(held(&["--bg"])).status.success());
    probe.answers(&["stop", s8], &mock, &format!("stopped {s8}\n"));
    let stopped = probe.job(s8);
    fs::remove_file(&release).unwrap();

    let prompt = "Never acknowledged.";
    let mut client = held(&["--bg", "--resume", &s, prompt])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    owned
        .recorded
        .push((client.id(), processes::started(client.id()).unwrap()));
    wait_for(Duration::from_secs(40), "a suspended Session", || {
        (!probe.read("daemon/roster.json")["workers"][s8].is_null()).then_some(())
    });
    owned.record();
    client.kill().unwrap();
    client.wait().unwrap();
    fs::write(&release, "").unwrap();
    wait_for(Duration::from_secs(20), "the job as it was", || {
        (probe.job(s8) == stopped).then_some(())
    });
    assert!(probe.read("daemon/roster.json")["workers"][s8].is_null());
    assert_eq!(probe.journal(&s).unwrap(), journal);
    assert_eq!(carrying(&mock, prompt), 0);
    owned.end();
}

/// A conversation that goes on takes its job alone, but holds up no other launch: the service
/// starts Sessions side by side.
#[test]
fn a_launch_does_not_wait_for_a_conversation_that_starts() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = replying(&probe, &["First reply from the mock."]);
    let s = printed_conversation(&probe, &mock);
    let s8 = &s[..8];
    // The service holds the start of this Session while the file is there.
    let hold = probe.profile.join(format!("hold-start-{s8}"));
    fs::write(&hold, "").unwrap();
    let mut client = probe
        .command(&probe.workspace, &["--bg", "--resume", &s], &mock)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    owned
        .recorded
        .push((client.id(), processes::started(client.id()).unwrap()));
    wait_for(Duration::from_secs(40), "the held start", || {
        probe.exists(&format!("jobs/{s8}")).then_some(())
    });
    let other = probe.bg(&["--bg"], &mock);
    owned.record();
    assert_eq!(other.status.code(), Some(0), "{}", other.stderr);
    assert!(hold.exists() && !probe.exists(&format!("jobs/{s8}/state.json")));
    fs::remove_file(hold).unwrap();
    // The held Client may have given up by now; the service then withdraws its Session.
    if client.wait().unwrap().success() {
        registered(&probe, s8);
    } else {
        wait_for(Duration::from_secs(20), "the withdrawal", || {
            (!probe.exists(&format!("jobs/{s8}"))).then_some(())
        });
    }
    owned.end();
}

/// A probe with a second mock Provider: a conversation made through OpenAI at `other`, whose
/// history the Anthropic Model at `mock` must not get without consent (root spec, "History
/// dispatch rule").
struct Two {
    probe: Probe,
    mock: MockProvider,
    other: MockProvider,
}

impl Two {
    fn new() -> Two {
        let probe = Probe::seeded();
        let mock = replying(&probe, &["Second reply from the mock."]);
        let folder = probe.dirs.harness().join("other");
        fs::create_dir_all(&folder).unwrap();
        let other = MockProvider::start(&folder, "First reply from the mock.");
        Two { probe, mock, other }
    }

    fn conversation(&self) -> String {
        let args = ["-p", "--model", OTHER_MODEL, "First prompt."];
        let mut command = self.probe.command(&self.probe.workspace, &args, &self.mock);
        command
            .env("OPENAI_API_KEY", OTHER_KEY)
            .env("OPENAI_BASE_URL", self.other.openai_base_url());
        printed_by(&self.probe, command)
    }

    /// Waits for the Session of `short` to stop at the history-transfer question, with nothing
    /// sent beyond the `sent` requests that made its conversations.
    fn waits(&self, short: &str, prompt: &str, sent: usize) {
        shows(&self.probe, short, QUESTION);
        let record = wait_for(Duration::from_secs(60), "a waiting Session", || {
            (self.probe.session(short)).filter(|record| record["status"] == "waiting")
        });
        assert!(record.get("waitingFor").is_none(), "{record}");
        assert_eq!(
            listed_entry(&self.probe, short, &self.mock)["state"],
            "blocked"
        );
        settled_output(&self.probe, short);
        self.nothing_sent(prompt, sent);
    }

    fn nothing_sent(&self, prompt: &str, sent: usize) {
        assert_eq!(carrying(&self.mock, "First prompt."), 0);
        assert_eq!(carrying(&self.mock, prompt), 0);
        assert_eq!(carrying(&self.other, "First prompt."), sent);
        assert_eq!(carrying(&self.other, prompt), 0);
    }
}

/// AC4, local only: the history of a conversation another Provider got waits at the
/// history-transfer question; refused, nothing is sent and the Session ends; accepted by an
/// attached Client, the prompt goes to the Active Model's Provider with the history.
#[test]
fn a_resume_to_another_provider_waits_for_consent() {
    let two = Two::new();
    let probe = &two.probe;
    let mut owned = Owned::new(probe);
    let refused = two.conversation();
    let accepted = two.conversation();
    let journal = probe.journal(&refused).unwrap();
    let before = probe.journal(&accepted).unwrap();

    let prompt = "Follow-up to refuse.";
    let run = probe.bg(&["--bg", "--resume", &refused, prompt], &two.mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    two.waits(&short, prompt, 2);
    owned.record();
    let mut client = attached(probe, &short, QUESTION);
    // Enter takes No, which has the focus.
    type_keys(&mut client, b"\r");
    wait_for(
        Duration::from_secs(30),
        "the refused Session to end",
        || {
            probe.read("daemon/roster.json")["workers"][&short]
                .is_null()
                .then_some(())
        },
    );
    drop(client);
    two.nothing_sent(prompt, 2);
    assert_eq!(probe.journal(&refused).unwrap(), journal);

    let prompt = "Follow-up to accept.";
    let run = probe.bg(&["--bg", "--resume", &accepted, prompt], &two.mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    two.waits(&short, prompt, 2);
    owned.record();
    assert_eq!(probe.journal(&accepted).unwrap(), before);
    let mut client = attached(probe, &short, QUESTION);
    accept(probe, &short, &mut client);
    assert_eq!(turn(&two.mock, prompt), history_then(prompt));
    wait_for(Duration::from_secs(20), "the appended Turn", || {
        probe
            .journal(&accepted)
            .filter(|text| text.contains("Second reply from the mock."))
    });
    idle(probe, &short);
    assert_eq!(carrying(&two.other, prompt), 0, "sent to the old Provider");
    drop(client);
    owned.end();
}

/// AC4, an obsolete route: the Provider the conversation last went to has no access in the
/// resumed Session, and the settings name another's Model. The prompt is neither sent to the old
/// route nor rerouted: the Session waits for consent, in a copy as in the conversation itself.
#[test]
fn a_prompt_for_an_obsolete_route_is_neither_sent_nor_rerouted() {
    let two = Two::new();
    let probe = &two.probe;
    let mut owned = Owned::new(probe);
    let s = two.conversation();
    let journal = probe.journal(&s).unwrap();
    fs::write(
        probe.profile.join("settings.json"),
        json!({"model": MAIN_MODEL}).to_string(),
    )
    .unwrap();
    // No `ANTHROPIC_MODEL`: the recorded route would be kept, had its Provider still access.
    let resume = |args: &[&str]| {
        let mut command = probe.command(&probe.workspace, args, &two.mock);
        command.env_remove("ANTHROPIC_MODEL");
        run(command)
    };
    let prompt = "Follow-up on the old route.";
    let run = resume(&["--bg", "--resume", &s, prompt]);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    two.waits(&short, prompt, 1);
    owned.record();

    // A copy of the waiting conversation asks again.
    let run = resume(&["--bg", "--resume", &s, prompt]);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let copy = short_of(&run.stdout);
    assert_ne!(copy, short);
    two.waits(&copy, prompt, 1);
    owned.record();
    assert_eq!(probe.journal(&s).unwrap(), journal);
    assert_eq!(journals(probe), std::slice::from_ref(&s));
    owned.end();
}
