//! The image paste key on a Windows pseudo console, driven through `tools/conpty-capture` and
//! checked against fixtures/terminal/image-paste-120x40.json (seam S2): Alt+V reads the clipboard
//! through the stand-in `powershell.exe` first on PATH (tools/clipboard-stand-in), so no
//! clipboard is read and no PowerShell starts. Each launch replays one recorded case: the draft's
//! rows and drawn cursor after each key, the notice of an empty clipboard, the transcript and the
//! request of a sent image (observed at the mock Provider), and an output without inline image
//! sequences (no APC, no `ESC ]1337`) with the image variable set as the recording set the
//! comparator's and unset.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    clipboard_stand_in, exit_by_ctrl_c_twice, inverse_cells, keys, observe_text, quick, row, text,
    tree, wait_for, wait_gone, Capture, Probe, Step, PRODUCT, TEMPORARY, VERSION,
};

/// The comparator's variable under Ryuzi's name (ADR 0004). Ryuzi reads no image variable: it
/// is set where the recording set the comparator's, to show that nothing changes.
const FORCE: &str = "RYUZI_FORCE_TERMINAL_IMAGES";

fn fixture() -> Json {
    common::fixture("terminal/image-paste-120x40.json")
}

fn case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    &fixture["expected"]["cases"][name]
}

/// The bytes of standard base64 `text`.
fn decoded(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {c}"),
    };
    let digits: Vec<u8> = text.bytes().filter(|c| *c != b'=').map(value).collect();
    let mut bytes = Vec::new();
    for chunk in digits.chunks(4) {
        let bits = chunk
            .iter()
            .enumerate()
            .fold(0u32, |bits, (i, d)| bits | (u32::from(*d) << (18 - 6 * i)));
        bytes.extend(&bits.to_be_bytes()[1..chunk.len()]);
    }
    bytes
}

/// A probe with the recorded 60x30 PNG in it, and its path.
fn probe_with_image(fixture: &Json) -> (Probe, PathBuf) {
    let probe = Probe::new();
    let png = probe.dir("assets").join("small.png");
    fs::write(&png, decoded(fixture["images"]["small"]["pngBase64"].str())).unwrap();
    (probe, png)
}

/// The stand-in's call log of a probe.
fn calls_log(probe: &Probe) -> PathBuf {
    probe.dir("clipboard").join("calls.jsonl")
}

/// A launch at 120x40 in a fresh trusted workspace, against `mock` with the Model selected, the
/// stand-in first on PATH answering `clipboard`, and the image variable set to `force`.
fn launch(
    probe: &Probe,
    mock: &MockProvider,
    clipboard: String,
    force: Option<&str>,
    steps: &[Step],
) -> Capture {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut extra = vec![
        (
            "PATH",
            format!(
                r"{};C:\Windows\System32;C:\Windows",
                clipboard_stand_in().display()
            ),
        ),
        ("CLIPBOARD_STAND_IN", clipboard),
        (
            "CLIPBOARD_STAND_IN_LOG",
            calls_log(probe).display().to_string(),
        ),
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
    ];
    if let Some(force) = force {
        extra.push((FORCE, force.to_owned()));
    }
    probe.launch_with(&[], &workspace, (120, 40), steps, &extra)
}

/// A mock Provider that answers the main Model's first request with `reply`. The title requests
/// of the prompt come from the helper Model's thread, without tools: they get the default reply
/// and never the one meant for the Turn, whichever thread reaches the mock first.
fn mock_replying(probe: &Probe, reply: &str) -> MockProvider {
    let dir = probe.dir("mock");
    let file = dir.join("queue-1.sse");
    fs::write(&file, common::mock::text_script("msg_0", reply)).unwrap();
    let file = file.display().to_string();
    MockProvider::start_with(
        &dir,
        &["--reply", "ok", "--target-tools", "--queue-events", &file],
    )
}

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

/// A row with its no-break spaces as spaces, trailing spaces trimmed.
fn plain(text: &str) -> String {
    text.replace('\u{a0}', " ").trim_end().to_owned()
}

/// The steps of a recorded case's `steps`: each key or text, and after Alt+V or a text a wait
/// for the draft's last recorded row, which shows once the clipboard was read or the text was
/// drawn: under load that can come after the quiet window a step's snapshot waits for.
fn replay(steps: &Json) -> Vec<Step> {
    let mut out = Vec::new();
    for step in steps.array() {
        let label = step["label"].str();
        match step.get("keys") {
            Some(names) => {
                let names = names.strings();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                if names == ["Alt+v"] {
                    out.push(quick(keys(&format!("{label}-key"), &names)));
                    let (_, last) = draft_rows(step).pop().unwrap();
                    let last = last.trim_start_matches('❯').trim();
                    out.push(wait_for(label, last));
                } else {
                    out.push(keys(label, &names));
                }
            }
            None => {
                out.push(quick(text(&format!("{label}-text"), step["text"].str())));
                let (_, last) = draft_rows(step).pop().unwrap();
                let last = last.trim_start_matches('❯').trim();
                out.push(wait_for(label, last));
            }
        }
    }
    out
}

/// A recorded step's draft rows, by row number.
fn draft_rows(step: &Json) -> Vec<(usize, String)> {
    let Json::Object(rows) = &step["draft"] else {
        panic!("no draft rows");
    };
    rows.iter()
        .map(|(index, text)| (index.parse().unwrap(), plain(text.str())))
        .collect()
}

/// Each step's draft rows and drawn cursor are the recording's.
fn assert_steps(capture: &Capture, steps: &Json, context: &str) {
    for step in steps.array() {
        let label = step["label"].str();
        let screen = capture.screen(label);
        for (index, expected) in draft_rows(step) {
            assert_eq!(
                plain(&row(screen, index)),
                expected,
                "{context}, {label}: row {index}"
            );
        }
        let cursor = step["cursor"].array();
        let cursor = (cursor[0].integer() as usize, cursor[1].integer() as usize);
        assert_eq!(
            inverse_cells(screen),
            [cursor],
            "{context}, {label}: drawn cursor"
        );
    }
}

/// The rows from the prompt's echo to the reply's first row are the recording's.
fn assert_transcript(screen: &Json, expected: &Json, context: &str) {
    let expected: Vec<String> = expected.strings().iter().map(|r| plain(r)).collect();
    let rows: Vec<String> = (0..40).map(|index| plain(&row(screen, index))).collect();
    let start = rows
        .iter()
        .position(|row| *row == expected[0])
        .unwrap_or_else(|| panic!("{context}: no echo {:?} in {rows:#?}", expected[0]));
    assert_eq!(
        rows[start..start + expected.len()],
        expected[..],
        "{context}: transcript"
    );
}

/// The main Model's request's first user message, from the prompt's text block on.
fn prompt_blocks(mock: &MockProvider, prompt: &str) -> Vec<Json> {
    let body = mock
        .log()
        .iter()
        .filter(|item| item["type"].str() == "request")
        .map(|item| Json::parse(item["bodyUtf8"].str()))
        .find(|body| body.get("tools").is_some())
        .expect("a request of the main Model");
    let blocks = body["messages"][0]["content"].array().to_vec();
    let start = blocks
        .iter()
        .position(|block| block["type"].str() == "text" && block["text"].str() == prompt)
        .unwrap_or_else(|| panic!("no block {prompt:?} in {blocks:?}"));
    blocks[start..].to_vec()
}

/// The `n`th image's stored path as `[Image: source: ...]` names it: Ryuzi's folder in the
/// temporary folder, the working folder's 16 hex digits, the Session's ID, `images\<n>.png`. The
/// file existed only during the launch (ADR 0019).
fn assert_source(text: &str, temp: &Path, n: usize, context: &str) {
    let path = text
        .strip_prefix("[Image: source: ")
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_else(|| panic!("{context}: {text:?}"));
    let rest = path
        .strip_prefix(&format!(r"{}\ryuzi\", temp.display()))
        .unwrap_or_else(|| panic!("{context}: {path:?} is not under {}", temp.display()));
    let parts: Vec<&str> = rest.split('\\').collect();
    assert_eq!(parts.len(), 4, "{context}: {path:?}");
    assert!(
        parts[0].len() == 16 && parts[0].bytes().all(|b| b.is_ascii_hexdigit()),
        "{context}: folder {:?}",
        parts[0]
    );
    assert_eq!(parts[1].len(), 36, "{context}: session {:?}", parts[1]);
    assert_eq!(&parts[2..], ["images", &format!("{n}.png")], "{context}");
    assert!(!Path::new(path).exists(), "{context}: {path} is left");
}

/// The request's blocks after the prompt's text: the recording's images, each the pasted PNG,
/// then a text naming where each was stored.
fn assert_request(blocks: &[Json], expected: &Json, fixture: &Json, temp: &Path, context: &str) {
    let expected = expected["blocks"].array();
    assert_eq!(blocks.len(), expected.len(), "{context}: blocks {blocks:?}");
    let small = fixture["images"]["small"]["pngBase64"].str();
    let mut sources = 0;
    for (block, recorded) in blocks.iter().zip(expected).skip(1) {
        match recorded["type"].str() {
            "image" => {
                assert_eq!(block["type"].str(), "image", "{context}");
                let source = &block["source"];
                let Json::Object(members) = source else {
                    panic!("{context}: source {source:?}");
                };
                let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
                assert_eq!(names, ["type", "media_type", "data"], "{context}");
                assert_eq!(source["type"].str(), "base64", "{context}");
                assert_eq!(source["media_type"].str(), "image/png", "{context}");
                assert_eq!(recorded["source"]["data"].str(), "{small}");
                assert_eq!(source["data"].str(), small, "{context}: image data");
            }
            _ => {
                sources += 1;
                assert_eq!(block["type"].str(), "text", "{context}");
                assert_source(block["text"].str(), temp, sources, context);
            }
        }
    }
}

/// The stand-in's calls: the recording's commands, with Ryuzi's `ryuzi-paste-` folder in the
/// comparator's `claude-paste-` folder's place, in a folder that is gone after the read.
fn assert_calls(probe: &Probe, expected: &Json, context: &str) {
    let log = fs::read_to_string(calls_log(probe)).unwrap();
    let calls: Vec<Json> = log.lines().map(Json::parse).collect();
    let expected = expected.array();
    assert_eq!(calls.len(), expected.len(), "{context}: calls {log}");
    let temp = probe.temp.display().to_string();
    for (call, recorded) in calls.iter().zip(expected) {
        let mut args = call["args"].strings();
        let command = args.last_mut().unwrap();
        if let Some(start) = command.find(".Save('") {
            let start = start + ".Save('".len();
            let end = start + command[start..].find('\'').unwrap();
            let path = command[start..end].to_owned();
            let folder = path
                .strip_prefix(&format!(r"{temp}\ryuzi-paste-"))
                .and_then(|rest| rest.strip_suffix(r"\clipboard.png"))
                .unwrap_or_else(|| panic!("{context}: save path {path:?}"));
            assert!(
                folder.len() == 32 && folder.bytes().all(|b| b.is_ascii_hexdigit()),
                "{context}: folder {folder:?}"
            );
            command.replace_range(start..end, r"{temp}\claude-paste-{hex32}\clipboard.png");
        }
        assert_eq!(args, recorded["args"].strings(), "{context}");
        assert_eq!(
            call["exit"].integer(),
            recorded["exit"].integer(),
            "{context}"
        );
    }
    let left: Vec<String> = fs::read_dir(&probe.temp)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("ryuzi-paste-"))
        .collect();
    assert!(left.is_empty(), "{context}: left {left:?}");
}

/// No inline image sequence: no APC (kitty graphics among them) and no iTerm2 image (R34).
fn assert_no_inline_images(capture: &Capture, context: &str) {
    assert_eq!(capture.raw_count(b"\x1b_"), 0, "{context}: APC");
    assert_eq!(capture.raw_count(b"\x1b]1337"), 0, "{context}: OSC 1337");
}

/// A recorded case with a send: its keys, its draft rows and drawn cursor after each, then Enter,
/// the transcript once the reply shows, the request and the stand-in's calls.
fn sent_case(name: &str, force: Option<&str>) {
    let fixture = fixture();
    let case = case(&fixture, name);
    let (probe, png) = probe_with_image(&fixture);
    let reply = case["reply"].str();
    let mock = mock_replying(&probe, reply);
    let mut steps = vec![composer()];
    steps.extend(replay(&case["steps"]));
    steps.push(keys("enter", &["Enter"]));
    steps.push(wait_for("sent", &format!("● {reply}")));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &mock,
        format!("image={}", png.display()),
        force,
        &steps,
    );
    assert_steps(&capture, &case["steps"], name);
    assert_transcript(capture.screen("sent"), &case["transcript"], name);
    let prompt = case["request"]["blocks"][0]["text"].str();
    let blocks = prompt_blocks(&mock, prompt);
    assert_request(&blocks, &case["request"], &fixture, &probe.temp, name);
    if let Some(calls) = fixture["clipboard"].get(name) {
        assert_calls(&probe, calls, name);
    }
    assert_eq!(tree(&probe.temp), TEMPORARY, "{name}: left after exit");
    assert_no_inline_images(&capture, name);
}

/// fixtures/terminal/image-paste-120x40.json, explore: three pastes, the keys over the chips,
/// and a prompt sent with the two chips left; the image variable set.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn image_paste_keys_and_request_as_recorded() {
    sent_case("explore", Some("1"));
}

/// fixtures/terminal/image-paste-120x40.json, unforced: a prompt typed right after the chip
/// comes after a space; the image variable unset.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_unforced_launch_sends_the_image_as_recorded() {
    sent_case("unforced", None);
}

/// A recorded case without a send: its keys, and its draft rows and drawn cursor after each.
fn draft_case(name: &str) {
    let fixture = fixture();
    let case = case(&fixture, name);
    let (probe, png) = probe_with_image(&fixture);
    let mock = mock_replying(&probe, "unused");
    let mut steps = vec![composer()];
    steps.extend(replay(&case["steps"]));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &mock,
        format!("image={}", png.display()),
        Some("1"),
        &steps,
    );
    assert_steps(&capture, &case["steps"], name);
    assert_no_inline_images(&capture, name);
}

/// fixtures/terminal/image-paste-120x40.json, keys2: Backspace at a chip's end and Delete at
/// its start remove it whole, Right and Left cross it whole, and Down into it lands at its end.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn chips_go_whole_as_recorded() {
    draft_case("keys2");
}

/// fixtures/terminal/image-paste-120x40.json, follow: a chip after typed text has no space
/// before it; a character typed right after a chip has one, unless a key came between or it is
/// closing punctuation.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_character_typed_after_a_chip_as_recorded() {
    draft_case("follow");
}

/// fixtures/terminal/image-paste-120x40.json, text: with text only on the clipboard Alt+V
/// pastes the text, after the image command found no image.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn clipboard_text_is_pasted_as_recorded() {
    let fixture = fixture();
    let case = case(&fixture, "text");
    let probe = Probe::new();
    let mock = mock_replying(&probe, "unused");
    let mut steps = vec![composer()];
    let step = &case["steps"][0];
    steps.push(quick(keys("paste-key", &["Alt+v"])));
    steps.push(wait_for("paste", "clipboard words"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &mock,
        "text=clipboard words".into(),
        Some("1"),
        &steps,
    );
    assert_steps(&capture, &Json::Array(vec![step.clone()]), "text");
    assert_calls(&probe, &fixture["clipboard"]["text"], "text calls");
    assert_no_inline_images(&capture, "text");
}

/// fixtures/terminal/image-paste-120x40.json, empty: with nothing on the clipboard the notice
/// row names Alt+V for about a second, and the draft stays empty.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_empty_clipboard_shows_the_notice_as_recorded() {
    assert_empty_notice("empty");
}

/// The recorded second starts when the notice appears, even if reading the clipboard took time.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_slow_clipboard_read_leaves_the_full_notice_time() {
    assert_empty_notice("slow-empty");
}

fn assert_empty_notice(clipboard: &str) {
    let fixture = fixture();
    let notice = &case(&fixture, "empty")["notice"];
    let text = "no image in clipboard · alt+v to paste images";
    let probe = Probe::new();
    let mock = mock_replying(&probe, "unused");
    let mut steps = vec![composer()];
    steps.push(quick(keys("paste-key", &["Alt+v"])));
    steps.push(quick(wait_for("notice", text)));
    steps.push(wait_gone("gone", text));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &mock, clipboard.into(), Some("1"), &steps);
    let row35 = notice["row35"].str();
    let pad: usize = row35["{padTo".len()..row35.find('}').unwrap()]
        .parse()
        .unwrap();
    assert_eq!(&row35[row35.find('}').unwrap() + 1..], text);
    let screen = capture.screen("notice");
    assert_eq!(row(screen, 35), format!("{}{text}", " ".repeat(pad)));
    assert_eq!(
        inverse_cells(screen),
        [(37, notice["cursor"][1].integer() as usize)]
    );
    assert_eq!(plain(&row(screen, 37)), "❯");
    let key = *capture.input_times("paste-key").last().unwrap();
    let shown = capture
        .output_time_of("to paste images", key)
        .expect("the notice");
    let gone = capture.snapshot_time("gone");
    // 997 ms in the recording; the wait for its going ends with a quiet window.
    assert!(
        (900..=2000).contains(&(gone - shown)),
        "the notice lasted {} ms",
        gone - shown
    );
    assert_eq!(plain(&row(capture.screen("gone"), 37)), "❯");
    assert_calls(&probe, &fixture["clipboard"]["empty"], "empty calls");
    assert_no_inline_images(&capture, "empty");
}

/// Replays one notice case of question-bindings-120x40.json: with the case's keybindings.json
/// and nothing on the clipboard, each recorded key shows the notice naming the last binding of
/// the paste that is left, with the recorded padding, or, bound to nothing, reads no clipboard
/// and shows none; the draft stays empty.
fn assert_profile_notice(name: &str) {
    let fixture = common::fixture("terminal/question-bindings-120x40.json");
    let case = &fixture["expected"]["notices"][name];
    let probe = Probe::new();
    if let Json::String(profile) = &case["profile"] {
        fs::write(
            probe.profile.join("keybindings.json"),
            fixture["profiles"][profile.as_str()].to_text(),
        )
        .unwrap();
    }
    let mock = mock_replying(&probe, "unused");
    let mut steps = vec![composer()];
    for key in case["keys"].array() {
        let label = key["label"].str();
        let input = key["input"].strings();
        let (last, first) = input.split_last().unwrap();
        for (i, name) in first.iter().enumerate() {
            steps.push(keys(&format!("{label}-{i}"), &[name.as_str()]));
        }
        match &key["notice"] {
            Json::String(row) => {
                let text = row.trim_start();
                steps.push(quick(keys(&format!("{label}-key"), &[last.as_str()])));
                steps.push(quick(wait_for(label, text)));
                steps.push(wait_gone(&format!("{label}-gone"), text));
            }
            _ => {
                steps.push(keys(&format!("{label}-key"), &[last.as_str()]));
                steps.push(observe_text(label, "no image in clipboard", 1500));
            }
        }
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &mock, "empty".into(), None, &steps);
    for key in case["keys"].array() {
        let label = key["label"].str();
        let screen = capture.screen(label);
        match &key["notice"] {
            Json::String(recorded) => assert_eq!(&row(screen, 35), recorded, "{name} {label}"),
            _ => assert!(!capture.waited(label), "{name} {label}: a notice"),
        }
        assert_eq!(
            plain(&row(screen, 37)),
            key["composer"]["37"].str(),
            "{name} {label}"
        );
    }
    let calls = fs::read_to_string(calls_log(&probe)).unwrap_or_default();
    assert_eq!(
        calls.lines().count(),
        case["clipboardReads"].array().len(),
        "{name}: clipboard reads {calls}"
    );
}

/// question-bindings-120x40.json, c-def and c-reb: the notice names Alt+V by default and the
/// chord Ctrl+K Ctrl+E when the profile moves the paste there; Alt+V, unbound, does nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_notice_names_the_profiles_paste_key() {
    assert_profile_notice("c-def");
    assert_profile_notice("c-reb");
}

/// question-bindings-120x40.json, c-both, c-shadow and c-shadow2: with both keys bound the
/// notice names the last, the chord; a later block that unbinds or rebinds the chord leaves
/// Alt+V.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_notice_names_the_last_paste_key_left() {
    assert_profile_notice("c-both");
    assert_profile_notice("c-shadow");
    assert_profile_notice("c-shadow2");
}

/// question-bindings-120x40.json, c-global and c-none: with every Chat binding of the paste
/// unbound the notice names no key, and with no key bound to it there is no notice.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_notice_names_no_key_when_chat_has_none() {
    assert_profile_notice("c-global");
    assert_profile_notice("c-none");
}
