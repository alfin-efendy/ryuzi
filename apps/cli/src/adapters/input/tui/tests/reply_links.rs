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
