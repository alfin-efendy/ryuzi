//! `logs` on a background Session (ticket f12-background-and-delegated-work/65), at seam AS4: the
//! profile, the service, its workers and the Sessions, and for the terminal case AS2, against
//! tests/fixtures/background/logs-piped.json and logs-retention-piped.json, with Ryuzi's name
//! (ADR 0001, ADR 0003) and the permission mode Ryuzi starts in (ADR 0025: manual mode, no
//! `← for agents` until the agent view is delivered). Without a helper Model no label is asked for
//! (report.rs), so a name is seeded into the job and the composer's rule carries none.
//!
//! The replay a pipe receives is drawn by the capture tool's screen model at the recording's
//! 200x50 and its cells are compared. The launches run under `NO_COLOR` in Windows Terminal, as
//! the recording's do, and each test ends the service and workers its profile records.

use super::attach::{s, spinner, utf8, Bench};
use super::*;
use common::json::Json;
use common::shell::{self, row, LOGO, PRODUCT, VERSION};

const LOGS: &str = include_str!("../../../../tests/fixtures/background/logs-piped.json");
const RETENTION: &str =
    include_str!("../../../../tests/fixtures/background/logs-retention-piped.json");

/// The worker's pseudo-console, which the replay draws (`expected.duringTurn.renderedAt`).
const SIZE: (usize, usize) = (200, 50);
const BUSY_FOOTER: &str = "  ⏸ manual mode on · esc to interrupt";
const IDLE_FOOTER: &str = "  ⏸ manual mode on · ? for shortcuts";
/// The recording's mock: each request for the main Model is held and released one event per
/// tick, and every other request is answered at once.
const HELD: [&str; 7] = [
    "--manual-ticks",
    "--target-model",
    MAIN_MODEL,
    "--reply",
    "Probe greeting",
    "--respond",
    "reply:Hello from the mock.",
];

fn rule() -> String {
    "─".repeat(SIZE.0)
}

/// The composer's row with nothing typed: its prompt sign and a no-break space.
fn composer() -> String {
    "❯\u{a0}".into()
}

/// The header of the Session's screen: Ryuzi's logo with its name, Model and Workspace
/// (ADR 0001, ADR 0003) on the rows the recording names (`expected.duringTurn.rows`).
fn header(bench: &Bench) -> Vec<(usize, String)> {
    let workspace = bench.workspace.to_string_lossy().into_owned();
    [
        format!("{PRODUCT} v{VERSION}"),
        format!("{MAIN_MODEL} · API Usage Billing"),
        workspace,
    ]
    .iter()
    .enumerate()
    .map(|(at, text)| (at + 1, format!("{} {text}", LOGO[at])))
    .collect()
}

/// The effort notice's row (`expected.startWindow`) for a replay taken by `to` after the Session
/// registered: shown in the first 9.3 s, and not compared later, since the notice leaves 10 s
/// after the Session first draws it, which a test waits for (`past_the_start_window`).
fn effort_row(to: Duration) -> Option<String> {
    (to < Duration::from_millis(9_300))
        .then(|| format!("{}◐ medium · /effort", " ".repeat(SIZE.0 - 20)))
}

/// The time since the Session of `registration` registered.
fn age(registration: &Value) -> Duration {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    Duration::from_millis(now.saturating_sub(number(&registration["startedAt"])))
}

fn rows_of(screen: &Json) -> String {
    (0..SIZE.1)
        .map(|index| format!("{index:2} {}", row(screen, index)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Compares every row of `screen`: the `rows` listed, where `{spinner}` stands for a spinner row
/// and `{done}` for the completion row, and every other row blank (`expected.otherRows`). The
/// effort notice's row is compared with `effort`, when the replay's time allows it.
#[track_caller]
fn assert_replay(screen: &Json, rows: &[(usize, String)], effort: Option<String>) {
    for index in 0..SIZE.1 {
        let shown = row(screen, index);
        let listed = rows.iter().find(|(at, _)| *at == index);
        let expected = match (listed, index) {
            (Some((_, text)), _) => text.clone(),
            (None, 45) => match &effort {
                Some(effort) => effort.clone(),
                None => continue,
            },
            (None, _) => String::new(),
        };
        let context = || format!("row {index}\n{}", rows_of(screen));
        match expected.as_str() {
            "{spinner}" => assert!(spinner(&shown), "{}", context()),
            "{done}" => assert!(
                shown.starts_with("✻ ") && shown.contains(" for ") && shown.contains(" · done "),
                "{}",
                context()
            ),
            text => assert_eq!(shown, text.trim_end_matches(' '), "{}", context()),
        }
    }
}

/// The styles of `screen` on `row`, as the screen model describes them.
fn styles(screen: &Json, row: usize) -> Vec<String> {
    (screen["styles"].array().iter())
        .filter(|run| run[0].integer() as usize == row)
        .map(|run| run[3].str().to_owned())
        .collect()
}

/// `logs <words>`, which succeeds with `stderr`: what it writes to the pipe.
#[track_caller]
fn logs(bench: &Bench, words: &[&str], stderr: &str) -> String {
    let args: Vec<&str> = ["logs"].iter().chain(words).copied().collect();
    let output = bench.piped(&args);
    assert_eq!(utf8(&output.stderr), stderr, "{args:?}");
    assert_eq!(output.status.code(), Some(0), "{args:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// The screen the replay `bytes` draws.
fn drawn(bench: &Bench, bytes: &str) -> Json {
    shell::rendered(bytes.as_bytes(), SIZE, &bench.term.dir("renders"))
}

/// `logs <short>` until the screen it draws satisfies `ready`, since the Session draws in its own
/// time.
#[track_caller]
fn replay_until(bench: &Bench, short: &str, what: &str, ready: impl Fn(&Json) -> bool) -> Json {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let screen = drawn(bench, &logs(bench, &[short], ""));
        if ready(&screen) {
            return screen;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}\n{}",
            rows_of(&screen)
        );
        thread::sleep(Duration::from_millis(200));
    }
}

/// Waits until the start window's effort notice has left the screen of `short`, and a moment
/// more: a Session ended sooner also leaves the fullscreen renderer unproven, and the next launch
/// would draw the classic one.
#[track_caller]
fn past_the_start_window(bench: &Bench, short: &str) {
    replay_until(bench, short, "the start window's end", |screen| {
        row(screen, 45).is_empty()
    });
    thread::sleep(Duration::from_secs(1));
}

/// `logs <words>`, which fails: its stderr, with nothing on stdout and status 1.
#[track_caller]
fn refused(bench: &Bench, words: &[&str]) -> String {
    let args: Vec<&str> = ["logs"].iter().chain(words).copied().collect();
    let output = bench.piped(&args);
    let stderr = utf8(&output.stderr);
    assert_eq!(utf8(&output.stdout), "", "{args:?}: {stderr}");
    assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
    stderr
}

/// A recorded text with Ryuzi's name and `short` for `{short}`.
fn ours(value: &Value, short: &str) -> String {
    ryuzi(value).replace("{short}", short)
}

/// AC1 at AS4 against `expected.startWindow`, `duringTurn` and `afterTurn`: the replay draws the
/// Session's screen as its console has it, in true colours under `NO_COLOR` (ADR 0025's default
/// mode), with the effort notice in the Session's first seconds only; the cursor stands at the
/// composer (`cursor`), and a resized console is replayed at its new size.
#[test]
fn logs_replay_the_screen_at_the_start_during_the_turn_and_after_it() {
    let mut bench = Bench::new(&HELD);
    let short = bench.bg("Say hello.");
    let session = bench.status(&short, "busy");
    let prompt = "❯ Say hello.";
    let during = |footer: &str| {
        let mut rows = header(&bench);
        rows.extend([
            (6, prompt.to_owned()),
            (44, "{spinner}".into()),
            (46, rule()),
            (47, composer()),
            (48, rule()),
            (49, footer.to_owned()),
        ]);
        rows
    };
    replay_until(&bench, &short, "the Turn's spinner", |screen| {
        row(screen, 6) == prompt && spinner(&row(screen, 44)) && row(screen, 49) == BUSY_FOOTER
    });

    let bytes = logs(&bench, &[&short], "");
    let taken = age(&session);
    let effort = effort_row(taken);
    assert!(
        effort.is_some(),
        "the first replay missed the start window: {taken:?}"
    );
    assert!(
        bytes.starts_with("\x1b[2J\x1b[m\x1b[H\x1b[2J\x1b[K"),
        "{:?}",
        &bytes[..bytes.len().min(40)]
    );
    let screen = drawn(&bench, &bytes);
    assert_replay(&screen, &during(BUSY_FOOTER), effort);
    assert_eq!(
        (
            screen["cursor"]["row"].integer(),
            screen["cursor"]["col"].integer()
        ),
        (47, 2)
    );
    // 24-bit colours under NO_COLOR, on the logo as on the composer's rule.
    for index in [1, 46] {
        let styles = styles(&screen, index);
        assert!(
            styles.iter().any(|style| style.contains("fg=#")),
            "row {index} has no true colour: {styles:?}"
        );
    }

    past_the_start_window(&bench, &short);
    let screen = drawn(&bench, &logs(&bench, &[&short], ""));
    assert_replay(&screen, &during(BUSY_FOOTER), Some(String::new()));

    bench.mock.tick(100);
    bench.status(&short, "idle");
    let after = replay_until(&bench, &short, "the Turn's end", |screen| {
        row(screen, 49) == IDLE_FOOTER && row(screen, 10).contains(" · done ")
    });
    let mut rows = header(&bench);
    rows.extend([
        (6, prompt.to_owned()),
        (8, "● Hello from the mock.".into()),
        (10, "{done}".into()),
        (46, rule()),
        (47, composer()),
        (48, rule()),
        (49, IDLE_FOOTER.into()),
    ]);
    assert_replay(&after, &rows, Some(String::new()));

    // The screen follows the console's size.
    let resized = json!({"op": "resize", "short": short, "cols": 120, "rows": 40});
    assert_eq!(bench.control(resized), json!({"ok": true, "op": "resize"}));
    let narrow = "─".repeat(120);
    let screen = replay_until(&bench, &short, "the resized screen", |screen| {
        row(screen, 36) == narrow && row(screen, 38) == narrow && row(screen, 39) == IDLE_FOOTER
    });
    let mut rows = header(&bench);
    rows.extend([
        (6, prompt.to_owned()),
        (8, "● Hello from the mock.".into()),
        (10, "{done}".into()),
        (36, narrow.clone()),
        (37, composer()),
        (38, narrow),
        (39, IDLE_FOOTER.into()),
    ]);
    assert_replay(&screen, &rows, Some(String::new()));
    let Bench { owned, .. } = bench;
    owned.end();
}

/// AC2 at AS4 against logs-retention-piped.json `expected.logs` and `expected.files`: while the
/// long reply is held halfway, the replay has none of its numbered rows; at the Turn's end it has
/// the last viewport only, rows 858 to 899 and the end marker, and the journal keeps all 900.
#[test]
fn logs_show_the_last_viewport_of_a_long_reply_and_the_journal_keeps_all_of_it() {
    let fixture = recorded(RETENTION);
    let expected = &fixture["expected"]["logs"];
    let marker = |index: usize| format!("BG_ROW_{index:04}");
    let lines: Vec<String> = (0..900).map(|index| marker(index) + "\n").collect();
    let reply = lines.concat() + "BG_LOG_END\n";
    let mut bench = Bench::with(|_, folder| {
        let script = folder.join("retention.sse");
        let mut texts: Vec<String> = lines.chunks(10).map(<[String]>::concat).collect();
        texts.push("BG_LOG_END\n".into());
        fs::write(&script, long_reply(&texts)).unwrap();
        [
            "--manual-ticks",
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "ok",
            "--queue-events",
            script.to_str().unwrap(),
        ]
        .map(String::from)
        .to_vec()
    });
    let short = bench.bg("BG_LOG_REQUEST");
    let session = bench.status(&short, "busy");
    // The start and block events and 45 deltas: BG_ROW_0000 to BG_ROW_0449.
    bench.mock.tick(47);
    let prompt = "❯ BG_LOG_REQUEST";
    replay_until(&bench, &short, "the Turn's spinner", |screen| {
        row(screen, 6) == prompt && spinner(&row(screen, 44)) && row(screen, 49) == BUSY_FOOTER
    });
    thread::sleep(Duration::from_millis(500));
    let held = logs(&bench, &[&short], "");
    let effort = effort_row(age(&session));
    assert_eq!(expected["duringTurn"]["distinctMarkerRows"], 0);
    assert!(!held.contains("BG_ROW_") && !held.contains("BG_LOG_END"));
    let mut rows = header(&bench);
    rows.extend([
        (6, prompt.to_owned()),
        (44, "{spinner}".into()),
        (46, rule()),
        (47, composer()),
        (48, rule()),
        (49, BUSY_FOOTER.into()),
    ]);
    assert_replay(&drawn(&bench, &held), &rows, effort);

    bench.mock.tick(100);
    bench.status(&short, "idle");
    replay_until(&bench, &short, "the Turn's end", |screen| {
        row(screen, 49) == IDLE_FOOTER && row(screen, 44).contains(" · done ")
    });
    let after = logs(&bench, &[&short], "");
    let effort = effort_row(age(&session));
    let recorded_rows = &expected["afterTurn"];
    let first = 858;
    assert_eq!(s(&recorded_rows["firstMarker"]), marker(first));
    let mut rows: Vec<(usize, String)> = (0..42)
        .map(|at| (at, format!("  {}", marker(first + at))))
        .collect();
    assert_eq!(rows[0].1, s(&recorded_rows["rows"]["0"]));
    assert_eq!(rows[41].1, s(&recorded_rows["rows"]["41"]));
    rows.extend([
        (42, s(&recorded_rows["rows"]["42"]).to_owned()),
        (44, "{done}".into()),
        (46, rule()),
        (47, composer()),
        (48, rule()),
        (49, IDLE_FOOTER.into()),
    ]);
    assert_replay(&drawn(&bench, &after), &rows, effort);
    let distinct = (0..900).filter(|index| after.contains(&marker(*index)));
    assert_eq!(
        distinct.count() as u64,
        number(&recorded_rows["distinctMarkerRows"])
    );
    assert!(after.contains("BG_LOG_END"));

    // `expected.files`: the journal keeps the whole reply, and nothing was written beside it.
    let id = s(&session["sessionId"]).to_owned();
    let (_, journal) = bench.journal(&id).unwrap();
    let kept = (journal.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|entry| entry["type"] == "assistant")
        .find_map(|entry| {
            entry["message"]["content"][0]["text"]
                .as_str()
                .map(str::to_owned)
        })
        .expect("the reply in the journal");
    let block = &fixture["expected"]["files"]["persistedAssistantBlock"];
    assert_eq!(kept.chars().count() as u64, number(&block["chars"]));
    assert_eq!(kept, reply);
    assert_eq!(fs::read_dir(&bench.workspace).unwrap().count(), 0);
    let Bench { owned, .. } = bench;
    owned.end();
}

/// A queued mock script of one text block in the deltas `texts`, ending the Turn.
fn long_reply(texts: &[String]) -> String {
    let mut events = vec![
        json!({"type": "message_start", "message": {"id": "msg_log_ret_1", "type": "message",
            "role": "assistant", "model": "{{model}}", "content": [], "stop_reason": null,
            "stop_sequence": null, "usage": {"input_tokens": 12, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0,
            "content_block": {"type": "text", "text": ""}}),
    ];
    events.extend(texts.iter().map(|text| {
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "text_delta", "text": text}})
    }));
    events.extend([
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": null},
            "usage": {"output_tokens": 500}}),
        json!({"type": "message_stop"}),
    ]);
    (events.iter())
        .map(|event| format!("event: {}\ndata: {event}\n\n", s(&event["type"])))
        .collect()
}

/// AC3 at AS4 against `expected.byPrefix`, `byName`, `wordOfThePrompt` and `twoWords`: the
/// Session is selected by its id, by a start of it and by a word of its name, which stderr
/// names; a word of the prompt alone lists the Session, and a name must be the only argument.
#[test]
fn logs_finds_a_session_by_its_id_a_prefix_and_its_name() {
    let fixture = recorded(LOGS);
    let expected = &fixture["expected"];
    let mut bench = Bench::new(&HELD);
    let short = bench.bg("Say hello.");
    bench.status(&short, "busy");
    let by_name = &expected["byName"];
    let word = &expected["wordOfThePrompt"];
    let greeting = &words(&by_name["argv"])[1..];
    assert_eq!(
        refused(&bench, greeting),
        ours(&by_name["duringTurn"]["stderrUtf8"], &short)
    );
    assert_eq!(
        refused(&bench, &words(&word["argv"])[1..]),
        ours(&word["beforeLabel"]["stderrUtf8"], &short)
    );
    assert_eq!(
        refused(&bench, &words(&expected["twoWords"]["argv"])[1..]),
        ours(&expected["twoWords"]["stderrUtf8"], &short)
    );

    bench.mock.tick(100);
    bench.status(&short, "idle");
    bench.seed_name(&short, "c12 probe greeting");
    replay_until(&bench, &short, "the Turn's end", |screen| {
        row(screen, 49) == IDLE_FOOTER && row(screen, 10).contains(" · done ")
    });
    // Every row but the timed effort notice's.
    let same = |bytes: &str| {
        let screen = drawn(&bench, bytes);
        (0..SIZE.1)
            .filter(|index| *index != 45)
            .map(|index| (row(&screen, index), styles(&screen, index)))
            .collect::<Vec<_>>()
    };
    let by_id = same(&logs(&bench, &[&short], ""));
    assert_eq!(same(&logs(&bench, &[&short[..4]], "")), by_id);
    let line = ours(&by_name["afterTurn"]["stderrUtf8"], &short);
    assert_eq!(same(&logs(&bench, greeting, &line)), by_id);
    assert_eq!(
        refused(&bench, &words(&word["argv"])[1..]),
        ours(&word["afterLabel"]["stderrUtf8"], &short)
    );

    // On a terminal the replay is followed by the name's line, which the replay had erased
    // (chunk-06334fgv.js `iRc`).
    let capture = bench.term.launch_with(
        &["logs", "greeting"],
        &bench.workspace,
        SIZE,
        &[shell::wait_exit("after-exit")],
        &bench.extra(),
    );
    assert_eq!(capture.exit_code(), 0);
    let screen = capture.screen("after-exit");
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
    let at = |text: &str| rows.iter().position(|row| row == text);
    let prompt = at("❯ Say hello.").unwrap_or_else(|| panic!("no replay\n{}", rows_of(screen)));
    let reply = at("● Hello from the mock.").expect("the reply");
    let named = at(line.trim_end()).unwrap_or_else(|| panic!("no name\n{}", rows_of(screen)));
    assert_eq!(reply, prompt + 2, "{}", rows_of(screen));
    assert!(named > reply + 30, "{}", rows_of(screen));
    let Bench { owned, .. } = bench;
    owned.end();
}

/// AC3 against `negativePaths`: a missing operand, a Session nobody has, an unknown option and
/// the variable that turns the agent view off refuse with the recorded words and start nothing.
#[test]
fn logs_refuses_a_missing_or_unknown_operand_and_the_disabled_agent_view() {
    let fixture = recorded(LOGS);
    let bench = Bench::new(&HELD);
    for case in fixture["negativePaths"].as_array().unwrap() {
        let mut extra = bench.extra();
        if case["environment"].is_string() {
            extra.push(("RYUZI_DISABLE_AGENT_VIEW", "1".into()));
        }
        let output = bench
            .term
            .run_piped_with(&words(&case["argv"]), &bench.workspace, &extra);
        let stderr = ryuzi(&case["stderrUtf8"]).replace("CLAUDE_CODE_", "RYUZI_");
        assert_eq!(utf8(&output.stderr), stderr, "{}", case["argv"]);
        assert_eq!(utf8(&output.stdout), s(&case["stdoutUtf8"]));
        assert_eq!(
            output.status.code().map(i64::from),
            case["exitCode"].as_i64()
        );
    }
    let Bench { owned, mock, .. } = bench;
    assert!(!owned.profile.join("daemon.lock").exists());
    assert!(mock.finish().is_empty());
    owned.end();
}

/// The Session process of `short`, by its registration and worker.
fn session_process(bench: &Bench, short: &str) -> (u32, u64) {
    let pid = number(&bench.session(short).unwrap()["pid"]) as u32;
    (pid, processes::started(pid).expect("the Session's process"))
}

/// Ends the Session process of `short` as the recording does, with the status 0xC0DE, and returns
/// its pid and the screen `logs` then replays, with both notices, while the replacement is due.
fn crash(bench: &mut Bench, short: &str) -> (u32, Json) {
    bench.owned.record();
    let (pid, started) = session_process(bench, short);
    assert!(processes::end_with(pid, started, 0xC0DE));
    let screen = replay_until(bench, short, "the crash's notices", |screen| {
        row(screen, 48).starts_with("[restarting")
    });
    (pid, screen)
}

/// The rows of a crashed Session's replay with `turn` above its composer: the two notices have
/// scrolled the screen two rows, the first one over the composer's lower rule
/// (`expected.afterSessionProcessDied`).
fn crashed_rows(bench: &Bench, turn: &[(usize, &str)], footer: &str) -> Vec<(usize, String)> {
    let died = &recorded(LOGS)["expected"]["afterSessionProcessDied"];
    let notice = |at: &str| s(&died["rows"][at]).replace("{rule172}", &"─".repeat(172));
    let mut rows: Vec<(usize, String)> = (header(bench).into_iter())
        .filter_map(|(at, text)| Some((at.checked_sub(2)?, text)))
        .collect();
    rows.extend(turn.iter().map(|(at, text)| (*at, (*text).to_owned())));
    rows.extend([
        (44, rule()),
        (45, composer()),
        (46, notice("46")),
        (47, footer.to_owned()),
        (48, notice("48")),
    ]);
    rows
}

/// Compares a crashed Session's replay with `rows`, its notices dimmed and the cursor below them
/// (`expected.afterSessionProcessDied.cursor`).
#[track_caller]
fn assert_crashed(screen: &Json, rows: &[(usize, String)]) {
    assert_replay(screen, rows, Some(String::new()));
    for index in [46, 48] {
        let styles = styles(screen, index);
        assert!(
            styles.iter().any(|style| style.contains("dim")),
            "row {index}: {styles:?}"
        );
    }
    assert_eq!(
        (
            screen["cursor"]["row"].integer(),
            screen["cursor"]["col"].integer()
        ),
        (49, 0)
    );
}

/// AC4 at AS4 against `expected.afterSessionProcessDied`, `afterStop` and `afterRm`: a Session
/// whose process died, during its Turn or after it, replays its screen with the notices of the
/// crash and of the restart while the replacement is due, and the restarted Session's own screen
/// afterwards; after a stop, after the service's idle exit and for a job `rm` removed `logs` says
/// why it cannot.
#[test]
fn logs_keeps_a_crashed_sessions_screen_and_says_why_it_cannot_replay_the_others() {
    let fixture = recorded(LOGS);
    let expected = &fixture["expected"];
    // The second Turn's reply follows the first's, as in the recording's mock.
    let mut replies = HELD.to_vec();
    replies.extend(["--respond", "reply:Second reply from the mock."]);
    let mut bench = Bench::new(&replies);
    // An idle Session keeps the service while the others end.
    let keeper = bench.bg("");
    bench.status(&keeper, "idle");

    let first = bench.bg("Say hello.");
    bench.status(&first, "busy");
    replay_until(&bench, &first, "the Turn's spinner", |screen| {
        spinner(&row(screen, 44)) && row(screen, 49) == BUSY_FOOTER
    });
    past_the_start_window(&bench, &first);
    let (_, screen) = crash(&mut bench, &first);
    let turn = [(4, "❯ Say hello."), (42, "{spinner}")];
    assert_crashed(&screen, &crashed_rows(&bench, &turn, BUSY_FOOTER));
    // Stopped while its restart is due: no worker replaces it.
    let stopped = bench.piped(&["stop", &first]);
    assert_eq!(stopped.status.code(), Some(0), "{}", utf8(&stopped.stderr));

    let second = bench.bg("Second task.");
    bench.status(&second, "busy");
    bench.mock.tick(100);
    bench.status(&second, "idle");
    replay_until(&bench, &second, "the Turn's end", |screen| {
        row(screen, 49) == IDLE_FOOTER && row(screen, 10).contains(" · done ")
    });
    past_the_start_window(&bench, &second);
    let (old, screen) = crash(&mut bench, &second);
    let turn = [
        (4, "❯ Second task."),
        (6, "● Second reply from the mock."),
        (8, "{done}"),
    ];
    assert_crashed(&screen, &crashed_rows(&bench, &turn, IDLE_FOOTER));

    // The restarted Session draws its own screen again, and nothing of the crashed one is left.
    wait_for(Duration::from_secs(60), "the restarted Session", || {
        let entries = fs::read_dir(bench.term.profile.join("sessions")).ok()?;
        (entries.flatten())
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .find(|record| {
                record["jobId"] == second.as_str()
                    && record["status"] == "idle"
                    && number(&record["pid"]) != u64::from(old)
            })
    });
    bench.owned.record();
    let screen = replay_until(&bench, &second, "the resumed conversation", |screen| {
        let text = rows_of(screen);
        text.contains("Second reply from the mock.")
            && !text.contains("session crashed")
            && row(screen, 49) == IDLE_FOOTER
    });
    let text = rows_of(&screen);
    assert_eq!(text.matches("Second task.").count(), 1, "{text}");
    assert_eq!(text.matches(PRODUCT).count(), 1, "{text}");
    assert!(!text.contains("restarting this session"), "{text}");

    // afterStop, with the service running: the keeper holds it.
    let stopped = bench.piped(&["stop", &second]);
    assert_eq!(stopped.status.code(), Some(0), "{}", utf8(&stopped.stderr));
    let after_stop = &expected["afterStop"];
    assert_eq!(
        refused(&bench, &[&second]),
        ours(&after_stop["serviceRunning"]["stderrUtf8"], &second)
    );

    // afterStop, with the service gone (stop-and-kill.json `expected.stop.service`).
    let stopped = bench.piped(&["stop", &keeper]);
    assert_eq!(stopped.status.code(), Some(0), "{}", utf8(&stopped.stderr));
    wait_for(Duration::from_secs(20), "the service's idle exit", || {
        (!bench.term.profile.join("daemon.lock").exists()).then_some(())
    });
    let exited = ours(&after_stop["serviceExited"]["stderrUtf8"], &second)
        .replace("cc-daemon-", "ryuzi-daemon-");
    assert_eq!(refused(&bench, &[&second]), exited);
    assert_eq!(refused(&bench, &[&first]), exited.replace(&second, &first));
    assert!(
        !bench.term.profile.join("daemon.lock").exists(),
        "started one"
    );

    // afterRm: the job is gone.
    let removed = bench.piped(&["rm", &second]);
    assert_eq!(
        utf8(&removed.stdout),
        format!(
            "removed {second}
"
        )
    );
    assert_eq!(removed.status.code(), Some(0), "{}", utf8(&removed.stderr));
    assert_eq!(
        refused(&bench, &[&second]),
        ours(&expected["afterRm"]["stderrUtf8"], &second)
    );
    let Bench { owned, .. } = bench;
    owned.end();
}
