use super::*;
use crate::adapters::input::debug;
use serde_json::Value;

const RECORDING: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/reply-links-120x40.json");

fn check_frames(classic: bool) {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let osc = regex::Regex::new(r"\x1b\]8;;[^\x1b]*\x1b\\").unwrap();
    for case in recording["cases"].as_array().unwrap() {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        let reply = case["reply"].as_str().unwrap();
        shell.transcript.push(Entry::reply(reply.into()));
        let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
        let expected = case["rows"].as_array().unwrap();
        let output = if classic {
            let mut colours = frame.colours;
            colours.level = theme::Level::None;
            let rows = view::classic_reply_rows(reply, WIDTH, colours, false);
            assert_eq!(rows.len(), expected.len());
            for (actual, row) in rows.iter().zip(expected) {
                assert_eq!(
                    osc.replace_all(actual, "").trim_end(),
                    row.as_str().unwrap()
                );
            }
            rows.join("\n")
        } else {
            let rows = shell.screen();
            let first = rows
                .iter()
                .position(|r| r == expected[0].as_str().unwrap())
                .unwrap();
            for (i, row) in expected.iter().enumerate() {
                assert_eq!(rows[first + i], row.as_str().unwrap());
            }
            let mut terminal =
                Terminal::new(TestBackend::new(WIDTH as u16, HEIGHT as u16)).unwrap();
            let drawn = terminal
                .draw(|area| area.render_widget(&frame, area.area()))
                .unwrap();
            frame.reply_links(drawn.buffer)
        };
        let links = case["links"].as_array().unwrap();
        assert_eq!(output.matches("\x1b]8;;").count(), links.len() * 2);
        for link in links {
            let target = link["target"].as_str().unwrap();
            let label = link["label"].as_str().unwrap();
            assert!(
                output.contains(&format!("\x1b]8;;{target}\x1b\\{label}\x1b]8;;\x1b\\")),
                "{output:?}"
            );
        }
    }
}

#[test]
fn fullscreen_reply_links() {
    check_frames(false);
}

#[test]
fn classic_reply_links() {
    check_frames(true);
}

fn clicked(reply: &str, button: u8, twice: bool) -> Vec<String> {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let log = opened.clone();
    shell.links.open = Box::new(move |url| log.lock().unwrap().push(url.to_owned()));
    // The test may itself run in VS Code's terminal.
    shell.links.vscode = false;
    shell.transcript.push(Entry::reply(reply.to_owned()));
    let row = shell
        .screen()
        .iter()
        .position(|r| r.starts_with("● "))
        .unwrap()
        + 1;
    let now = Instant::now();
    let send = |shell: &mut Shell, event, action| {
        let report = format!("\x1b[<{event};4;{row}{action}");
        for input in keys::Parser::default().push(&report) {
            shell.input(input, now, WIDTH, HEIGHT);
        }
    };
    send(&mut shell, 0, 'M');
    assert!(opened.lock().unwrap().is_empty());
    send(&mut shell, button, 'm');
    if twice {
        send(&mut shell, 0, 'M');
    }
    shell.tick(now + Duration::from_millis(499));
    assert!(opened.lock().unwrap().is_empty());
    shell.tick(now + Duration::from_millis(500));
    let result = opened.lock().unwrap().clone();
    result
}

#[test]
fn modified_release_opens_the_target_after_the_selection_delay() {
    let link = "[Guide](file:///D:/sample/docs/guide.md)";
    assert!(clicked(link, 0, false).is_empty());
    assert_eq!(
        clicked("X[Guide](https://example.invalid)", 16, false),
        ["https://example.invalid"]
    );
    assert!(clicked("[X](https://example.invalid) after", 16, false).is_empty());
    assert!(clicked("XX[Guide](https://example.invalid)", 16, false).is_empty());
    assert_eq!(
        clicked("[文](file:///D:/sample/docs/)", 8, false),
        ["file:///D:/sample/docs/"]
    );
    assert!(clicked(link, 16, true).is_empty());
    assert!(clicked(r"D:\sample\docs\guide.md", 16, false).is_empty());
    assert_eq!(
        clicked(link, 16, false),
        ["file:///D:/sample/docs/guide.md"]
    );
    assert_eq!(
        clicked("https://example.invalid/page.", 8, false),
        ["https://example.invalid/page"]
    );
}

#[test]
fn a_failed_start_is_one_warning_in_the_debug_log() {
    let folder = Scratch::new("link-start");
    let file = folder.0.join("debug.txt");
    let options = debug::Options {
        file: Some(file.to_str().unwrap().to_owned()),
        ..Default::default()
    };
    let started = debug::start(&options, |_| None);
    debug::proceed();
    // A refused target and a program that started return the same, and leave no line.
    super::super::reply_links::log_failed_start(Ok(()));
    let failure = "Could not start nowhere to open a link: gone";
    super::super::reply_links::log_failed_start(Err(failure.into()));
    drop(started);
    let log = std::fs::read_to_string(&file).unwrap_or_default();
    // Other tests of this process may write to the log while it is open: only the opener's lines.
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("open a link")).collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(
        lines[0].ends_with(" [WARN] Could not start nowhere to open a link: gone"),
        "{log}"
    );
}

#[test]
fn bare_file_uri_has_a_click_target_without_osc() {
    assert_eq!(
        clicked("file:///D:/sample/docs/", 16, false),
        ["file:///D:/sample/docs/"]
    );
}

const URL_CLICKS: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/url-clicks-120x40.json");

/// What the stand-in browser was asked to open.
type Opened = Arc<Mutex<Vec<String>>>;

fn url_case(name: &str) -> Value {
    let recording: Value = serde_json::from_str(URL_CLICKS).unwrap();
    let cases = recording["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["name"] == name);
    case.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The reports in `raw`, at `now`. A release after a selection would write this machine's
/// clipboard, so no release here copies.
fn report(shell: &mut Shell, raw: &str, now: Instant) {
    for input in keys::Parser::default().push(raw) {
        shell.selection.copy_on_select = Some(false);
        shell.input(input, now, WIDTH, HEIGHT);
    }
}

/// A click with `button` on the screen cell (`row`, `column`).
fn click(shell: &mut Shell, button: u8, (row, column): (usize, usize), now: Instant) {
    let (x, y) = (column + 1, row + 1);
    let raw = format!("\x1b[<{button};{x};{y}M\x1b[<{button};{x};{y}m");
    report(shell, &raw, now);
}

/// The shell takes its links into a list and starts no program.
fn stand_in(shell: &mut Shell) -> Opened {
    let opened = Opened::default();
    let log = opened.clone();
    shell.links.open = Box::new(move |url| log.lock().unwrap().push(url.to_owned()));
    opened
}

/// The quoted arguments of a recorded printf command, a line each.
fn printed(command: &str) -> String {
    let lines = command.split('\'').skip(3).step_by(2);
    lines.map(|line| format!("{line}\n")).collect::<String>() + "line3\nline4\n"
}

/// A shell at the recorded case's screen before its first click.
fn recorded<'a>(boot: &'a mut Boot, case: &Value) -> Shell<'a> {
    let name = case["name"].as_str().unwrap();
    let script = &case["script"][0];
    let mut turns = Vec::new();
    for tool in script["toolUses"].as_array().into_iter().flatten() {
        let mut input = tool["input"].as_object().unwrap().clone();
        if let Some(path) = input.get_mut("file_path") {
            *path = r"D:\p\ws\note.txt".into();
        }
        turns.push(Content::ToolUse(ToolUse {
            id: format!("toolu_{}", turns.len()),
            name: tool["name"].as_str().unwrap().into(),
            input,
        }));
    }
    let mut turns: Vec<Vec<Content>> = turns.into_iter().map(|call| vec![call]).collect();
    turns.push(text(script["reply"].as_str().unwrap_or("DONE")));
    let asks = name.starts_with("permission");
    let allowed: &[&str] = if asks { &[] } else { &["Bash", "Write"] };
    let launch = permission::Launch {
        allow: allowed
            .iter()
            .map(|rule| Rule::parse(rule).unwrap())
            .collect(),
        ..permission::Launch::default()
    };
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: None,
    };
    let provider = anthropic().turns(turns).shared();
    let policy = Policy::new(&launch, &[], true);
    let (mut shell, record) =
        tool_shell_with(boot, provider, policy, None, places, Vec::new(), true);
    if let Some(command) = script["toolUses"][0]["input"]["command"].as_str() {
        put_file(
            &record.files,
            Path::new(command),
            printed(command).as_bytes(),
        );
    }
    if let Some(command) = script["shell"].as_str() {
        let row = case["rows"]["7"].as_str().unwrap();
        let output = format!("{}\n", row.trim_start_matches([' ', '⎿', '\u{a0}']));
        put_file(&record.files, Path::new(command), output.as_bytes());
    }
    if let Some(rules) = case["footerLinksRegexes"].as_array() {
        shell.conversation.footer = super::super::footer::Footer::from("", rules);
    }
    if let Some(prompt) = script["prompt"].as_str() {
        if asks || name.starts_with("question") {
            shell.enter(prompt);
            let asked = if asks {
                "Do you want to "
            } else {
                "Chat about this"
            };
            shell.wait(|shell| shell.screen().iter().any(|row| row.contains(asked)));
        } else {
            shell.prompt(prompt);
        }
    } else if let Some(command) = script["shell"].as_str() {
        shell.key(Key::Char('!'));
        shell.prompt(command);
    } else if let Some(command) = script["command"].as_str() {
        shell.enter(command);
    } else {
        for (line, typed) in script["draft"].as_array().unwrap().iter().enumerate() {
            if line > 0 {
                report(&mut shell, "\n", Instant::now());
            }
            for c in typed.as_str().unwrap().chars() {
                shell.key(Key::Char(c));
            }
        }
    }
    shell
}

/// The cell of a recorded `[row, column]`.
fn cell(value: &Value) -> Option<(usize, usize)> {
    let at = |index: usize| value[index].as_u64().map(|n| n as usize);
    Some((at(0)?, at(1)?))
}

/// The rows above the input box.
fn above_the_box(shell: &Shell) -> Vec<String> {
    shell.screen()[..33].to_vec()
}

/// Replays the recorded clicks of `case`: each opens what the comparator's stand-in was given,
/// or nothing, 500 ms after the last release and once.
fn replay_clicks(shell: &mut Shell, case: &Value) {
    let name = case["name"].as_str().unwrap();
    let opened = stand_in(shell);
    let mut now = Instant::now();
    for raw in case["open"].as_array().into_iter().flatten() {
        report(shell, raw.as_str().unwrap(), now);
        now += Duration::from_secs(1);
        shell.tick(now);
    }
    for step in case["steps"].as_array().unwrap() {
        let label = step["label"].as_str().unwrap();
        let before = above_the_box(shell);
        opened.lock().unwrap().clear();
        now += Duration::from_secs(1);
        let gap = step["gapMs"].as_u64().unwrap_or_default();
        let writes: Vec<(u64, String)> = (step["raw"].as_array().unwrap().iter())
            .zip([0, gap])
            .map(|(raw, at)| (at, on_screen(shell, case, step, raw.as_str().unwrap(), at)))
            .collect();
        // What opened, and the millisecond of the step it did: 500 ms after the release of the
        // write the recording names.
        let mut seen: Vec<(String, u64)> = Vec::new();
        let end = writes.last().unwrap().0 + 1300;
        for ms in 0..=end {
            let at = now + Duration::from_millis(ms);
            for (_, raw) in writes.iter().filter(|(written, _)| *written == ms) {
                report(shell, raw, at);
            }
            shell.tick(at);
            let opened = opened.lock().unwrap();
            for url in &opened[seen.len()..] {
                seen.push((url.clone(), ms));
            }
        }
        let expected: Vec<(String, u64)> = (step["opened"].as_array().unwrap().iter())
            .enumerate()
            .map(|(index, url)| {
                let release = step["release"][index].as_u64().unwrap() as usize;
                (url.as_str().unwrap().to_owned(), writes[release].0 + 500)
            })
            .collect();
        assert_eq!(seen, expected, "{name}: {label}");
        now += Duration::from_millis(end);
        assert_eq!(
            above_the_box(shell) != before,
            step["transcriptChanged"].as_bool().unwrap(),
            "{name}: {label}"
        );
        if let Some(cursor) = cell(&step["cursorCell"]) {
            assert!(shell.inverse().contains(&cursor), "{name}: {label}");
        }
    }
}

/// The recorded reports of `raw` at the cells that hold the recorded text here: Ryuzi's dialogs
/// are not as tall as the comparator's, so a clicked row is found by what it says. A row that
/// was blank stays where it was. `at` is the write's time in the step.
fn on_screen(shell: &Shell, case: &Value, step: &Value, raw: &str, at: u64) -> String {
    let (row, column) = cell(&step[if at == 0 { "at" } else { "then" }]).unwrap();
    let recorded = case["rows"][row.to_string()].as_str().unwrap_or_default();
    if recorded.is_empty() || step["kind"] == "drag" {
        return raw.to_owned();
    }
    let screen = shell.screen();
    // The footer's row names what Ryuzi has no screen for after its badges.
    let same = |drawn: &String| drawn == recorded || (row == 39 && recorded.starts_with(drawn));
    let found = (0..screen.len())
        .filter(|&y| !screen[y].is_empty() && same(&screen[y]))
        .min_by_key(|&y| y.abs_diff(row));
    let found =
        found.unwrap_or_else(|| panic!("{}: no row {recorded:?} in {screen:#?}", case["name"]));
    raw.replace(
        &format!(";{};{}", column + 1, row + 1),
        &format!(";{};{}", column + 1, found + 1),
    )
}

/// The recorded case `name` from its setup to its last click.
fn url_clicks(name: &str) {
    let mut boot = Boot::default();
    let case = url_case(name);
    let mut shell = recorded(&mut boot, &case);
    // A running call's dot would blink on the computer's clock, a change that no click made.
    shell.conversation = shell.conversation.with_reduced_motion(true);
    shell.links.vscode = false;
    replay_clicks(&mut shell, &case);
}

#[test]
fn url_clicks_in_a_reply() {
    url_clicks("reply");
}

#[test]
fn url_clicks_in_a_submitted_prompt() {
    url_clicks("prompt");
}

#[test]
#[cfg(windows)]
fn url_clicks_in_tool_results() {
    url_clicks("result");
}

#[test]
#[cfg(windows)]
fn url_clicks_beside_a_url_in_an_opened_result() {
    url_clicks("result_beside");
}

#[test]
fn url_clicks_in_shell_output() {
    url_clicks("bang");
}

#[test]
fn url_clicks_in_a_commands_result() {
    url_clicks("command");
}

#[test]
fn url_clicks_in_the_draft() {
    url_clicks("draft");
}

#[test]
fn url_clicks_in_the_footer() {
    url_clicks("footer");
}

#[test]
fn url_clicks_in_a_permission_prompt() {
    url_clicks("permission");
}

#[test]
fn url_clicks_on_a_url_that_wraps_in_a_permission_prompt() {
    url_clicks("permission_wrap");
}

#[test]
fn url_clicks_in_a_question() {
    url_clicks("question");
}

/// The comparator wraps a question too long for its row behind a bar and opens its URL whole
/// (question_wrap). Ryuzi draws it on one row that the screen's edge cuts, and a click there
/// opens what the recorded one does.
#[test]
fn url_clicks_on_a_question_the_screen_cuts_open_the_whole_url() {
    let mut boot = Boot::default();
    let case = url_case("question_wrap");
    let mut shell = recorded(&mut boot, &case);
    shell.links.vscode = false;
    let opened = stand_in(&mut shell);
    let screen = shell.screen();
    let row = (screen.iter())
        .position(|row| row.contains("Open https://example.invalid/dialog-wrap"))
        .unwrap();
    assert_eq!(wrap::cells(&screen[row]), 120, "{screen:#?}");
    let now = Instant::now();
    let click = format!("\x1b[<16;20;{0}M\x1b[<16;20;{0}m", row + 1);
    report(&mut shell, &click, now);
    shell.tick(now + Duration::from_secs(1));
    let expected = case["steps"][0]["opened"][0].as_str().unwrap();
    assert_eq!(*opened.lock().unwrap(), [expected]);
}

/// The VS Code cases and the reply frames, in a process of their own with `TERM_PROGRAM=vscode`:
/// a variable set in this one would reach the tests beside it.
#[test]
#[cfg(windows)]
fn url_clicks_in_vs_code_are_left_to_the_terminal() {
    const CHILD: &str = "RYUZI_TEST_VSCODE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        for name in ["vs_reply", "vs_result", "vs_footer"] {
            let mut boot = Boot::default();
            let case = url_case(name);
            let mut shell = recorded(&mut boot, &case);
            replay_clicks(&mut shell, &case);
        }
        // The links keep their OSC 8 sequences.
        check_frames(false);
        check_frames(true);
        return;
    }
    let name = concat!(
        "adapters::input::tui::tests::reply_links::",
        "url_clicks_in_vs_code_are_left_to_the_terminal"
    );
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--test-threads=1"])
        .env(CHILD, "1")
        .env("TERM_PROGRAM", "vscode")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A `file:///` URL outside a reply goes to the same opener, with its checks, as one in a reply
/// (chunk-hzjkm5a6.js `xdr`; not recorded, as opening one starts the file manager).
#[test]
fn a_file_url_in_a_tool_result_goes_to_the_opener() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.links.vscode = false;
    let opened = stand_in(&mut shell);
    let line = "see file:///D:/sample/docs/guide.md.";
    shell.transcript.push(result("/context", line));
    let screen = shell.screen();
    let row = screen.iter().position(|r| r.contains("file:")).unwrap();
    let column = screen[row].chars().position(|c| c == 'f').unwrap();
    let now = Instant::now();
    click(&mut shell, 16, (row, column), now);
    shell.tick(now + Duration::from_millis(500));
    assert_eq!(*opened.lock().unwrap(), ["file:///D:/sample/docs/guide.md"]);
}

/// The jump pill lies over the transcript's last row: a click on it is the pill's, and what the
/// row under it says opens nowhere.
#[test]
fn a_url_under_the_jump_pill_does_not_open() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.links.vscode = false;
    let opened = stand_in(&mut shell);
    let line = format!("https://a.invalid/{}", "y".repeat(90));
    for _ in 0..40 {
        shell.transcript.push(result("/context", &line));
    }
    shell.screen();
    shell.input(Input::Key(Key::PageUp), Instant::now(), WIDTH, HEIGHT);
    let pill = "(ctrl+End)";
    let screen = shell.screen();
    let row = screen.iter().position(|r| r.contains(pill)).unwrap();
    let column = screen[row].chars().position(|c| c == '(').unwrap();
    let now = Instant::now();
    click(&mut shell, 16, (row, column), now);
    shell.tick(now + Duration::from_secs(1));
    assert_eq!(*opened.lock().unwrap(), Vec::<String>::new());
    assert!(!shell.screen().iter().any(|r| r.contains(pill)));
}

/// The shell the tests build has no stand-in until a test gives it one: a link it would open
/// fails that test.
#[test]
#[should_panic(expected = "a test would open https://example.invalid/unopened")]
fn a_clicked_link_without_a_stand_in_fails_the_test() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.links.vscode = false;
    let line = "see https://example.invalid/unopened";
    shell.transcript.push(result("/context", line));
    let screen = shell.screen();
    let row = screen.iter().position(|r| r.contains("see https")).unwrap();
    let column = screen[row].find("https").unwrap();
    let now = Instant::now();
    click(&mut shell, 16, (row, column), now);
    shell.tick(now + Duration::from_secs(1));
}

/// The pinned prompt covers the transcript's first row: what that row says opens nowhere.
#[test]
fn a_url_under_the_pinned_prompt_does_not_open() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.links.vscode = false;
    let opened = stand_in(&mut shell);
    shell.transcript.push(result("/context", "start"));
    let link = "[Guide](https://a.invalid/guide)";
    for _ in 0..40 {
        shell.transcript.push(Entry::reply(link.to_owned()));
    }
    shell.screen();
    shell.input(Input::Key(Key::PageUp), Instant::now(), WIDTH, HEIGHT);
    let screen = shell.screen();
    assert!(screen[0].starts_with("❯ /context"), "{screen:#?}");
    let now = Instant::now();
    for column in 0..12 {
        click(&mut shell, 16, (0, column), now);
    }
    shell.tick(now + Duration::from_secs(1));
    assert_eq!(*opened.lock().unwrap(), Vec::<String>::new());
}

/// What a click with Ctrl opens on each screen row that shows `part`, one list a row.
pub(super) fn opened_on_rows(shell: &mut Shell, part: &str) -> Vec<Vec<String>> {
    shell.links.vscode = false;
    let opened = stand_in(shell);
    let now = Instant::now();
    let screen = shell.screen();
    let shown = (screen.iter().enumerate()).filter_map(|(y, row)| Some((y, row, row.find(part)?)));
    shown
        .enumerate()
        .map(|(index, (y, row, at))| {
            let now = now + Duration::from_secs(index as u64);
            click(shell, 16, (y, wrap::cells(&row[..at])), now);
            shell.tick(now + Duration::from_millis(500));
            std::mem::take(&mut *opened.lock().unwrap())
        })
        .collect()
}

/// A shell in which a call of `tool` with `input` waits for its answer.
fn asked<'a>(boot: &'a mut Boot, tool: &str, input: &Value) -> Shell<'a> {
    recorded(
        boot,
        &serde_json::json!({
            "name": "permission",
            "script": [{"prompt": "Go.", "toolUses": [{"name": tool, "input": input}]}],
        }),
    )
}

/// A word that starts the next row because the URL before it fills its own is no part of the URL
/// (chunk-jejvrp4j.js `yx`: a wrap that left a space out joins nothing).
#[test]
fn a_url_that_fills_its_row_ends_before_the_next_word() {
    // The room of the running call's row, `$ ` included, and of the dialog's block.
    for (room, row) in [(115 - 2, "  ⎿  $ "), (116, " │ ")] {
        let head = "https://example.invalid/";
        let url = format!("{head}{}", "u".repeat(room - "curl ".len() - head.len()));
        for rest in [" -o out && echo then", "\necho then && echo more"] {
            let mut boot = Boot::default();
            let command = format!("curl {url}{rest}");
            let mut shell = asked(
                &mut boot,
                "Bash",
                &serde_json::json!({ "command": command }),
            );
            let full = format!("{row}curl {url}");
            let screen = shell.screen();
            assert!(screen.contains(&full), "{screen:#?}");
            // Both the running call and the dialog show the command.
            let opened = opened_on_rows(&mut shell, head);
            assert_eq!(opened, [[url.clone()], [url.clone()]], "{row}{rest}");
        }
    }
}

/// A WebFetch prompt's URL wraps at the screen's edge, in the dialog and in the call's row.
#[test]
fn url_clicks_on_a_long_url_in_a_fetch_prompt() {
    let url = format!(
        "https://example.invalid/fetch?f=1&{}&end=kkkk",
        "f".repeat(150)
    );
    let mut boot = Boot::default();
    let input = serde_json::json!({"url": url, "prompt": "Read it."});
    let mut shell = asked(&mut boot, "WebFetch", &input);
    for part in ["https://example.invalid/", "&end=kkkk"] {
        let opened = opened_on_rows(&mut shell, part);
        assert_eq!(
            opened,
            [[url.clone()], [url.clone()]],
            "{part}: {:#?}",
            shell.screen()
        );
    }
}

/// A prompt waiting in the queue is drawn under the running Turn's rows, wrapped as a submitted
/// one.
#[test]
fn url_clicks_on_a_long_url_in_a_queued_prompt() {
    let url = format!(
        "https://example.invalid/queued?q=1&{}&end=kkkk",
        "q".repeat(150)
    );
    let prompt = format!("Open {url} now.");
    for part in ["https://example.invalid/", "&end=kkkk"] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        shell.queue = Queue::from([Effect::Submit(prompt.as_str().into())]);
        let opened = opened_on_rows(&mut shell, part);
        assert_eq!(opened, [[url.clone()]], "{part}: {:#?}", shell.screen());
    }
}

/// The preview of a question's option wraps in its box.
#[test]
fn url_clicks_on_a_long_url_in_a_questions_preview() {
    let url = format!(
        "https://example.invalid/preview?p=1&{}&end=kkkk",
        "p".repeat(100)
    );
    let option = |label: &str, preview: &str| serde_json::json!({"label": label, "description": "It.", "preview": preview});
    let options = [
        option("Yes", &format!("See {url}\nnext line")),
        option("No", "Nothing."),
    ];
    let mut boot = Boot::default();
    let mut shell = recorded(
        &mut boot,
        &serde_json::json!({
            "name": "question",
            "script": [{"prompt": "Ask me.", "toolUses": [{"name": "AskUserQuestion", "input": {
                "questions": [{"question": "Which?", "header": "Link", "multiSelect": false,
                    "options": options}],
            }}]}],
        }),
    );
    for part in ["https://example.invalid/", "&end=kkkk"] {
        let opened = opened_on_rows(&mut shell, part);
        assert_eq!(opened, [[url.clone()]], "{part}: {:#?}", shell.screen());
    }
}

/// A plan's URL wraps in the column of its dialog.
#[test]
fn url_clicks_on_a_long_url_in_a_plan() {
    let url = format!(
        "https://example.invalid/plan?p=1&{}&end=kkkk",
        "p".repeat(150)
    );
    let mut boot = Boot::default();
    let mut shell = planning(
        &mut boot,
        &format!(
            "Read {url} first.
"
        ),
    );
    shell.enter("Plan it.");
    shell.take_until(|shell| shell.conversation.undrawn_prompt());
    publish_plan(&mut shell, HEIGHT);
    for part in ["https://example.invalid/", "&end=kkkk"] {
        let opened = opened_on_rows(&mut shell, part);
        assert_eq!(opened, [[url.clone()]], "{part}: {:#?}", shell.screen());
    }
}

/// A URL that wraps in a plan of the transcript opens whole, and none does where the rejected
/// plan's box may have cut it.
#[test]
fn url_clicks_on_a_long_url_in_a_plan_that_was_answered() {
    let url = format!(
        "https://example.invalid/plan?p=1&{}&end=kkkk",
        "p".repeat(150)
    );
    let text = format!("Read {url} first.");
    let approved = Entry::ApprovedPlan {
        text: text.clone(),
        path: None,
    };
    let rejected = |text: String| Entry::RejectedPlan {
        preceding: Vec::new(),
        text,
    };
    let short = "https://example.invalid/short".to_owned();
    for (entry, expected) in [
        (approved, vec![url.clone()]),
        (rejected(text), Vec::new()),
        (rejected(short.clone()), vec![short]),
    ] {
        for part in ["https://example.invalid/", "&end=kkkk"] {
            let mut boot = Boot::default();
            let mut shell = shell(&mut boot, talk(chat(&[])).0);
            shell.transcript.push(entry.clone());
            for opened in opened_on_rows(&mut shell, part) {
                assert_eq!(opened, expected, "{part}: {:#?}", shell.screen());
            }
        }
    }
}

/// The summary that the detailed transcript shows after a compaction wraps as other text does.
#[test]
fn url_clicks_on_a_long_url_in_a_summary() {
    let url = format!(
        "https://example.invalid/sum?s=1&{}&end=kkkk",
        "s".repeat(150)
    );
    let laid = Entry::Summary(format!("Read {url} first.\n\nThen stop.")).laid(120, false, false);
    // The label, the URL's two rows, a blank one and the last line.
    assert_eq!(laid.rows.len(), 5);
    let joined: Vec<usize> = laid.copying.joins.iter().map(|(row, _)| *row).collect();
    assert_eq!(joined, [2]);
}
