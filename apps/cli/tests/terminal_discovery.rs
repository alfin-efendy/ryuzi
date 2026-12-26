//! Discovering and dismissing a command or a mention on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the discovery fixtures after Ryuzi's identity
//! substitutions (seams S2 and S4): the command menu, its filters, Tab and aliases, its
//! dismissal and negative paths, user and project commands, the @ list outside and inside git,
//! and both renderers.
//!
//! Ryuzi ships only /batch (background/batch-command-120x40.json), /debug
//! (terminal/debug-command-120x40.json) and /loop among the bundled skills.
//! Its lists omit the other bundled rows, and its description column follows the fixtures'
//! rule from its own commands (23 cells,
//! from /auto-mode-setup and /team-onboarding). Rows that depend on an Active Model are blank
//! (ADR 0018). A submitted file or folder mention is checked against the mock Provider: its row
//! under the prompt and what the request attaches; the other submissions are not.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::json::{quote, Json};
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    assert_drawn_cursor, assert_rows, drawn_rows, ending_at, forward, keys, keys_apart, row, sleep,
    text, tree, wait_exit, wait_for, Capture, Probe, Step, DEFAULT_FOOTER, PRODUCT, TEMPORARY,
    VERSION,
};

/// The description column of Ryuzi's own commands: 4, the 16 cells of '/auto-mode-setup', 3.
const COLUMN: usize = 23;
const ESC_HINT: &str = "esc again to clear";

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

fn rule(columns: usize) -> String {
    "─".repeat(columns)
}

/// A menu entry's first row: the marker, the label padded to `column`, the description.
fn entry(selected: bool, label: &str, description: &str, column: usize) -> String {
    let marker = if selected { "  ❯ " } else { "    " };
    let pad = column - 4 - label.chars().count();
    format!("{marker}{label}{}{description}", " ".repeat(pad))
}

/// A row that continues a description at `column`.
fn continued(text: &str, column: usize) -> String {
    format!("{}{text}", " ".repeat(column))
}

/// An @ list row.
fn mention(selected: bool, path: &str) -> String {
    let marker = if selected { "  ❯ " } else { "    " };
    format!("{marker}+ {path}")
}

/// `text` cut to `room` cells, ending with '…' when cut.
fn cut(text: &str, room: usize) -> String {
    match text.chars().count() <= room {
        true => text.to_owned(),
        false => format!("{}…", text.chars().take(room - 1).collect::<String>()),
    }
}

/// `rows` placed from screen row `first`.
fn from(first: usize, rows: &[String]) -> Vec<(usize, String)> {
    (first..).zip(rows.iter().cloned()).collect()
}

/// Blank screen rows `range`.
fn blank(range: std::ops::RangeInclusive<usize>) -> Vec<(usize, String)> {
    range.map(|row| (row, String::new())).collect()
}

/// The fullscreen composer with a one-row draft at `size`: the rules and the draft.
fn composer_rows(size: (usize, usize), draft: &str) -> Vec<(usize, String)> {
    let (columns, rows) = size;
    vec![
        (rows - 4, rule(columns)),
        (rows - 3, format!("❯\u{a0}{draft}")),
        (rows - 2, rule(columns)),
    ]
}

/// Ryuzi's built-in rows as the menu lists them, with their descriptions.
const BUILT_INS: [(&str, &str); 67] = [
    ("/add-dir", "Add a working directory"),
    ("/auto-mode-setup", "Teach auto mode about your environment"),
    (
        "/autocompact",
        "Set how full the context gets before auto-summarizing",
    ),
    (
        "/background",
        "Send this session to the background and free the terminal",
    ),
    (
        "/branch",
        "Create a branch of the current conversation at this point",
    ),
    ("/btw", "Ask a side question without interrupting Ryuzi"),
    ("/bug", "Report a bug or share your session"),
    ("/cd", "Move this session to a new working directory"),
    ("/clear", "Start a new session with empty context; loops carry over, and the old one stays in /resume"),
    ("/color", "Set the prompt bar color for this session"),
    (
        "/compact",
        "Free up context by summarizing the conversation so far",
    ),
    ("/config", "Open settings"),
    // ADR 0061 adds /connect to the recorded inventory.
    ("/connect", "Connect a Provider and manage its accounts"),
    ("/context", "Show what fills the context"),
    (
        "/copy",
        "Copy the last response to clipboard (/copy 2 for the one before)",
    ),
    ("/diff", "Toggle the diff panel showing uncommitted changes"),
    ("/effort", "Set the model's effort level"),
    ("/exit", "Exit the CLI"),
    ("/export", "Export this session to a file or clipboard"),
    ("/fast", "Toggle fast mode"),
    ("/feedback", "Send feedback to the hosted service or report a bug"),
    (
        "/focus",
        "Toggle focus view: just your prompt, summary, and response",
    ),
    (
        "/fork",
        "Copy this conversation into a new background session and keep working here",
    ),
    ("/goal", "Set a goal Ryuzi checks before stopping"),
    ("/help", "Show help and available commands"),
    ("/hooks", "View hook configurations for tool events"),
    ("/ide", "Manage IDE integrations and show status"),
    ("/keybindings", "Open your keyboard shortcuts file"),
    (
        "/list-agents",
        "List subagents, teammates, and other Ryuzi sessions you can message",
    ),
    ("/login", "Switch Provider accounts"),
    ("/logout", "Sign out from your Provider account"),
    ("/mcp", "Manage MCP servers"),
    ("/memory", "Inspect loaded instruction files"),
    ("/mobile", "Show QR code to download the hosted mobile app"),
    ("/model", "Choose a Model, its effort or a Combo"),
    ("/output-style", "List output styles or switch to one"),
    ("/permissions", "Manage allow and deny tool permission rules"),
    ("/plan", "Turn on plan mode or view the plan"),
    ("/plugin", "Manage Ryuzi plugins"),
    ("/powerup", "Learn Ryuzi features in short lessons"),
    ("/radio", "Listen to the hosted lo-fi radio"),
    ("/recap", "Generate a one-line session recap now"),
    ("/release-notes", "View release notes"),
    (
        "/reload-plugins",
        "Activate pending plugin changes in the current session",
    ),
    (
        "/reload-skills",
        "Pick up skills added or changed on disk during this session",
    ),
    ("/rename", "Rename the current conversation"),
    ("/resume", "Resume a previous session"),
    ("/rewind", "Restore earlier code, conversation, or both"),
    ("/scroll-speed", "Adjust mouse wheel scroll speed"),
    ("/skills", "List available skills"),
    (
        "/status",
        "Show version, account, model, MCP servers, and setup warnings",
    ),
    ("/stickers", "Check Ryuzi sticker availability"),
    (
        "/subtask",
        "Send a subagent off with your full context; its result comes back here",
    ),
    ("/tasks", "View and manage this session's background work"),
    (
        "/terminal-setup",
        "Check terminal setup (Shift+Enter already works in Windows Terminal 1.25 or later)",
    ),
    ("/theme", "Change the theme"),
    (
        "/tui",
        "Set the terminal UI renderer (classic | fullscreen)",
    ),
    ("/usage", "Show session cost, plan usage, and activity stats"),
    ("/workflows", "Browse running and completed workflows"),
    (
        "/batch",
        "Plan a large change; background agents each open a PR",
    ),
    ("/debug", "Turn on debug logging and investigate problems"),
    // The bundled workflow (F12 R79), tagged as the recorded menus tag it.
    (
        "/deep-research",
        "[dynamic workflow] Deep research harness — fan-out web searches, fetch sources, adversarially verify claims, synthesize a cited report.",
    ),
    (
        "/init",
        "Initialize a new AGENTS.md file with codebase documentation",
    ),
    ("/insights", "Generate a report analyzing your Ryuzi sessions"),
    (
        "/loop",
        "Run a task again and again, at an interval or at the model's pace",
    ),
    ("/statusline", "Set up the status line"),
    (
        "/team-onboarding",
        "Help teammates ramp on Ryuzi with a guide from your usage",
    ),
];

fn described(name: &str) -> &'static str {
    BUILT_INS
        .iter()
        .find(|(label, _)| *label == name)
        .map(|(_, description)| *description)
        .unwrap_or_else(|| panic!("no built-in {name}"))
}

/// Built-in entries on one row each, the one at `selected` marked.
fn entries(names: &[&str], selected: Option<usize>, column: usize) -> Vec<String> {
    names
        .iter()
        .enumerate()
        .map(|(index, name)| entry(Some(index) == selected, name, described(name), column))
        .collect()
}

/// The profile after a launch that wrote nothing but `extra`.
fn assert_profile(probe: &Probe, extra: &[&str], context: &str) {
    let mut expected = vec![".ryuzi.json".to_string()];
    expected.extend(extra.iter().map(|name| name.to_string()));
    expected.sort();
    assert_eq!(tree(&probe.profile), expected, "{context}: profile");
    assert_eq!(tree(&probe.temp), TEMPORARY, "{context}: temporary");
}

fn history(probe: &Probe) -> Vec<String> {
    probe
        .history()
        .iter()
        .map(|record| record["display"].str().to_owned())
        .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn hooks_panel_is_read_only() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let profile = probe.seed_profile(&[&workspace]);
    let file = probe.dir("ws/.ryuzi").join("settings.json");
    let settings = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo sample"}]}]}}"#;
    fs::write(&file, settings).unwrap();
    let steps = [
        composer(),
        text("type", "/hooks"),
        keys("list", &["Enter"]),
        keys("detail", &["Enter"]),
        keys("back", &["Esc"]),
        keys("closed", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    probe.assert_no_provider_request();
    assert_eq!(tree(&workspace), [".ryuzi", ".ryuzi/settings.json"]);
    assert_eq!(fs::read_to_string(file).unwrap(), settings);
    assert_eq!(tree(&probe.profile), [".ryuzi.json"]);
    assert_eq!(fs::read(probe.global_state_path()).unwrap(), profile);
    for label in ["list", "back"] {
        assert_rows(
            capture.screen(label),
            &[
                (30, "  1 hook on 1 event".into()),
                (35, "  ❯ [Project] echo sample   Bash · command".into()),
            ],
            label,
        );
    }
    assert_rows(
        capture.screen("detail"),
        &[(27, "  Command hook".into()), (34, "   echo sample".into())],
        "detail",
    );
    assert_rows(capture.screen("closed"), &blank(9..=35), "closed");
    assert_drawn_cursor(capture.screen("closed"), 37, 2, "closed");
    assert_eq!(capture.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_command_menu_in_the_fullscreen_renderer() {
    // fixtures/discovery/slash-menu-120x40.json
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let first = [
        "/add-dir",
        "/auto-mode-setup",
        "/autocompact",
        "/background",
        "/branch",
    ];
    let mut open = from(31, &entries(&first, Some(0), COLUMN));
    open.extend(composer_rows((120, 40), "/"));
    let last = [
        "/init",
        "/insights",
        "/loop",
        "/statusline",
        "/team-onboarding",
    ];
    let up = from(31, &entries(&last, Some(4), COLUMN));
    // /cd sorts before /clear; at column 23 every description takes one row.
    let middle = ["/bug", "/cd", "/clear", "/color", "/compact"];
    let clear = from(31, &entries(&middle, Some(2), COLUMN));
    let mut closed = blank(31..=35);
    closed.extend(composer_rows((120, 40), "/"));
    let mut steps = vec![composer()];
    for (step, rows) in [
        (text("open", "/"), &open),
        (keys("up", &["Up"]), &up),
        (keys("down", &["Down"]), &open),
        (keys("clear", &["Down"; 8]), &clear),
        (keys("esc", &["Esc"]), &closed),
    ] {
        steps.extend(drawn_rows(step, rows, 40));
    }
    steps.push(keys("exit", &["Ctrl+C", "Ctrl+C"]));
    steps.push(wait_exit("exited"));
    let capture = probe.launch(&workspace, (120, 40), &steps);
    assert_rows(capture.screen("open"), &open, "120x40 open");
    assert_drawn_cursor(capture.screen("open"), 37, 3, "120x40 open");
    assert_rows(capture.screen("up"), &up, "120x40 up wraps to the last");
    assert_rows(
        capture.screen("down"),
        &open,
        "120x40 down wraps to the first",
    );
    assert_rows(
        capture.screen("clear"),
        &clear,
        "120x40 /clear in the middle row",
    );
    assert_rows(capture.screen("esc"), &closed, "120x40 esc");
    assert_drawn_cursor(capture.screen("esc"), 37, 3, "120x40 esc");
    assert_eq!(capture.exit_code(), 0);
    assert_profile(&probe, &[], "120x40");

    // fixtures/discovery/slash-menu-80x24.json: cells 23-77 hold a description.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut open = from(
        15,
        &entries(
            &["/add-dir", "/auto-mode-setup", "/autocompact"],
            Some(0),
            COLUMN,
        ),
    );
    open.push((
        18,
        entry(
            false,
            "/background",
            "Send this session to the background and free the",
            COLUMN,
        ),
    ));
    open.push((19, continued("terminal", COLUMN)));
    open.extend(composer_rows((80, 24), "/"));
    // /loop takes two rows; /insights above it does not fit and is left out.
    let up = vec![
        (
            15,
            entry(
                false,
                "/loop",
                "Run a task again and again, at an interval or at the",
                COLUMN,
            ),
        ),
        (16, continued("model's pace", COLUMN)),
        (
            17,
            entry(false, "/statusline", described("/statusline"), COLUMN),
        ),
        (
            18,
            entry(
                true,
                "/team-onboarding",
                "Help teammates ramp on Ryuzi with a guide from your",
                COLUMN,
            ),
        ),
        (19, continued("usage", COLUMN)),
    ];
    // The comparator's window: at most half its rows above the selected entry, then what fits
    // below, then more above. /branch below /background takes two rows and does not fit, so
    // /add-dir fills the top row (differential of wave 7, menu80 walk03).
    let mut background = from(
        15,
        &entries(
            &["/add-dir", "/auto-mode-setup", "/autocompact"],
            None,
            COLUMN,
        ),
    );
    background.push((
        18,
        entry(
            true,
            "/background",
            "Send this session to the background and free the",
            COLUMN,
        ),
    ));
    background.push((19, continued("terminal", COLUMN)));
    let mut steps = vec![composer()];
    for (step, rows) in [
        (text("open", "/"), &open),
        (keys("up", &["Up"]), &up),
        (keys("down", &["Down"]), &open),
        (keys("down3", &["Down"; 3]), &background),
    ] {
        steps.extend(drawn_rows(step, rows, 24));
    }
    steps.push(keys("exit", &["Ctrl+C", "Ctrl+C"]));
    steps.push(wait_exit("exited"));
    let capture = probe.launch(&workspace, (80, 24), &steps);
    assert_rows(capture.screen("open"), &open, "80x24 open");
    assert_drawn_cursor(capture.screen("open"), 21, 3, "80x24 open");
    assert_rows(capture.screen("up"), &up, "80x24 up");
    assert_rows(capture.screen("down"), &open, "80x24 down");
    assert_rows(capture.screen("down3"), &background, "80x24 /background");
    assert_profile(&probe, &[], "80x24");
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn skill_panel_is_read_only() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let state = probe.seed_profile(&[&workspace]);
    let skills = workspace.join(".ryuzi/skills");
    for name in ["alpha", "beta"] {
        let dir = skills.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), name).unwrap();
    }
    let before = tree(&workspace);
    let steps = [
        composer(),
        text("skills", "/skills"),
        keys("open", &["Enter"]),
        keys("down", &["Down"]),
        keys("close", &["Esc"]),
        text("draft", "still here"),
        keys("clear", &["Ctrl+U"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let mut rows = from(
        32,
        &[
            "▔".repeat(120),
            "  Skills".into(),
            "  2 skills".into(),
            String::new(),
            "  ❯ ✔ alpha   project · < 20 tokens".into(),
            "    ✔ beta    project · < 20 tokens".into(),
            String::new(),
            "  ↑/↓ to navigate · Esc to close".into(),
        ],
    );
    assert_rows(capture.screen("open"), &rows, "skills");
    rows[4].1 = "    ✔ alpha   project · < 20 tokens".into();
    rows[5].1 = "  ❯ ✔ beta    project · < 20 tokens".into();
    assert_rows(capture.screen("down"), &rows, "skills down");
    for (label, draft) in [("close", ""), ("draft", "still here")] {
        assert_rows(
            capture.screen(label),
            &composer_rows((120, 40), draft),
            label,
        );
    }
    probe.assert_no_provider_request();
    assert_profile(&probe, &[], "skills");
    assert_eq!(fs::read(probe.global_state_path()).unwrap(), state);
    assert_eq!(tree(&workspace), before);
    for name in ["alpha", "beta"] {
        let path = skills.join(name).join("SKILL.md");
        assert_eq!(fs::read_to_string(path).unwrap(), name);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_then_a_prompt() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings("{\"model\":\"claude-opus-5-5\"}\n");
    let mock = MockProvider::start(&probe.dir("mock"), "ok");
    let steps = [
        composer(),
        text("help", "/help"),
        keys("general", &["Enter"]),
        keys("commands", &["Right"]),
        keys("close", &["Esc"]),
        text("prompt", "hello"),
        keys("send", &["Enter"]),
        wait_for("reply", "● ok"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    let fixture = common::fixture("discovery/filter-and-help.json");
    let steps = &fixture["steps"];
    assert_eq!(
        row(capture.screen("general"), 25),
        steps[5]["rows"]["25"].str()
    );
    assert_eq!(
        row(capture.screen("commands"), 5),
        steps[6]["rows"]["5"].str()
    );
    assert_drawn_cursor(capture.screen("close"), 37, 2, "after help");
    assert_eq!(history(&probe), ["/help", "hello"]);
    let rows = (0..40).map(|i| row(capture.screen("reply"), i)).collect();
    let requests: Vec<_> = mock
        .log()
        .iter()
        .filter(|record| record["type"].str() == "request")
        .map(|record| Json::parse(record["bodyUtf8"].str()))
        .collect();
    assert_eq!(requests.len(), 1);
    assert_submitted(
        &(rows, requests.into_iter().next().unwrap()),
        "hello",
        None,
        None,
        None,
        None,
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn filtering_tab_and_aliases() {
    // fixtures/discovery/filter-and-help.json, aliases.json and argument-commands.json.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let steps = [
        composer(),
        text("he", "/he"),
        keys("last", &["Down"; HE.len() - 1]),
        keys("wrap", &["Down"]),
        keys("emptied", &["Backspace"; 3]),
        text("he again", "/he"),
        keys("tab", &["Tab"]),
        keys("tab cleared", &["Backspace"; 6]),
        text("new", "/new"),
        keys("new cleared", &["Backspace"; 4]),
        text("rename", "/ren"),
        keys("rename tab", &["Tab"]),
        keys("rename cleared", &["Backspace"; 8]),
        text("qui", "/qui"),
        keys("quit", &["Enter"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let mut he = from(31, &entries(&HE[..5], Some(0), COLUMN));
    he.extend(composer_rows((120, 40), "/he"));
    assert_rows(capture.screen("he"), &he, "/he");
    assert_drawn_cursor(capture.screen("he"), 37, 5, "/he");
    let last = from(31, &entries(&HE[HE.len() - 5..], Some(4), COLUMN));
    assert_rows(capture.screen("last"), &last, "/he last");
    assert_rows(capture.screen("wrap"), &he, "/he wraps to /help");
    let mut emptied = blank(31..=35);
    emptied.extend(composer_rows((120, 40), ""));
    assert_rows(capture.screen("emptied"), &emptied, "backspace closes");
    assert_rows(capture.screen("he again"), &he, "/he again");
    // Tab completes '/help ' and shows the hint one cell after the drawn cursor.
    let mut tab = blank(31..=35);
    tab.push((37, "❯\u{a0}/help  [command]".into()));
    assert_rows(capture.screen("tab"), &tab, "tab");
    assert_drawn_cursor(capture.screen("tab"), 37, 8, "tab");
    let mut new = vec![(31, String::new())];
    new.push((32, entry(true, "/clear (new)", described("/clear"), COLUMN)));
    new.extend(from(33, &entries(&["/fork", "/cd", "/init"], None, COLUMN)));
    new.extend(composer_rows((120, 40), "/new"));
    assert_rows(capture.screen("new"), &new, "/new");
    // The description pass finds /tui by 'renderer'.
    let rename = [
        (33, String::new()),
        (34, entry(true, "/rename", described("/rename"), COLUMN)),
        (35, entry(false, "/tui", described("/tui"), COLUMN)),
        (37, "❯\u{a0}/ren".into()),
    ];
    assert_rows(capture.screen("rename"), &rename, "/ren");
    let rename_tab = [(35, String::new()), (37, "❯\u{a0}/rename  [name]".into())];
    assert_rows(capture.screen("rename tab"), &rename_tab, "/ren tab");
    let qui = [
        (34, String::new()),
        (35, entry(true, "/exit (quit)", "Exit the CLI", COLUMN)),
        (37, "❯\u{a0}/qui".into()),
    ];
    assert_rows(capture.screen("qui"), &qui, "/qui");
    assert_eq!(capture.exit_code(), 0, "selected /exit (quit)");

    // The alias typed in full with the menu closed.
    let steps = [
        composer(),
        text("quit", "/quit"),
        keys("esc", &["Esc"]),
        keys("enter", &["Enter"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let quit = [
        (35, entry(true, "/exit (quit)", "Exit the CLI", COLUMN)),
        (37, "❯\u{a0}/quit".into()),
    ];
    assert_rows(capture.screen("quit"), &quit, "/quit");
    assert_rows(capture.screen("esc"), &blank(31..=35), "/quit esc");
    assert_eq!(capture.exit_code(), 0, "typed /quit");
    assert_eq!(history(&probe), ["/quit", "/quit"]);
    assert_profile(&probe, &["history.jsonl"], "aliases");
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dismissing_the_menu_and_unknown_commands() {
    // fixtures/discovery/esc-in-filtered-menu.json and unknown-command.json.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let steps = [
        composer(),
        text("he", "/he"),
        keys("left", &["Left"]),
        keys("esc", &["Esc"]),
        sleep("pause", 1500),
        keys("armed", &["Esc"]),
        sleep("expired", 1200),
        text("type x", "x"),
        wait_for("x", "No commands match \"/hxe\""),
        keys("backspace", &["Backspace"]),
        keys("closed", &["Esc"]),
        keys_apart("cleared", &["Esc", "Esc"], 150),
        text("z", "z"),
        keys("z gone", &["Backspace"]),
        text("unknown", "/nosuchcommand"),
        keys("unknown enter", &["Enter"]),
        text("slash", "/"),
        keys("slash esc", &["Esc"]),
        keys("slash enter", &["Enter"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let open = [(31, entry(true, "/help", described("/help"), COLUMN))];
    assert_rows(capture.screen("he"), &open, "/he");
    assert_rows(capture.screen("left"), &open, "left keeps the menu");
    assert_drawn_cursor(capture.screen("left"), 37, 4, "left");
    let mut closed = blank(31..=35);
    closed.extend(composer_rows((120, 40), "/he"));
    assert_rows(capture.screen("esc"), &closed, "esc closes the menu");
    assert_drawn_cursor(capture.screen("esc"), 37, 4, "esc keeps the cursor");
    let armed = [(35, ending_at(ESC_HINT, 118)), (37, "❯\u{a0}/he".into())];
    assert_rows(capture.screen("armed"), &armed, "a second esc arms");
    assert_rows(capture.screen("expired"), &closed, "the hint expires");
    let x = [
        (35, "  No commands match \"/hxe\"".into()),
        (37, "❯\u{a0}/hxe".into()),
    ];
    assert_rows(capture.screen("x"), &x, "typing reopens");
    assert_drawn_cursor(capture.screen("x"), 37, 5, "x");
    assert_rows(capture.screen("backspace"), &open, "backspace");
    assert_rows(capture.screen("closed"), &closed, "closed again");
    let mut cleared = blank(31..=35);
    cleared.extend(composer_rows((120, 40), ""));
    assert_rows(capture.screen("cleared"), &cleared, "close, arm, clear");
    assert_rows(capture.screen("z"), &[(37, "❯\u{a0}z".into())], "z");
    let unknown = [
        (35, "  No commands match \"/nosuchcommand\"".into()),
        (37, "❯\u{a0}/nosuchcommand".into()),
    ];
    assert_rows(capture.screen("unknown"), &unknown, "no match");
    assert_drawn_cursor(capture.screen("unknown"), 37, 16, "no match");
    let notice = "∷ Unknown command: /nosuchcommand".to_string();
    let entered = [
        (6, notice.clone()),
        (7, String::new()),
        (35, String::new()),
        (37, "❯\u{a0}".into()),
    ];
    assert_rows(capture.screen("unknown enter"), &entered, "unknown");
    let slash = [
        (6, notice.clone()),
        (31, entry(true, "/add-dir", described("/add-dir"), COLUMN)),
    ];
    assert_rows(capture.screen("slash"), &slash, "the menu over the notice");
    let lone = [
        (6, notice),
        (7, String::new()),
        (8, "❯ Commands are in the form /command [args]".into()),
        (9, String::new()),
        (37, "❯\u{a0}".into()),
    ];
    assert_rows(capture.screen("slash enter"), &lone, "a lone slash");
    assert_eq!(history(&probe), ["/he", "/nosuchcommand", "/"]);
    assert_profile(&probe, &["history.jsonl"], "dismissal");

    // fixtures/discovery/unavailable-commands.json, --disable-slash-commands.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let steps = [
        composer(),
        text("slash", "/"),
        text("help", "help"),
        keys("enter", &["Enter"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &["--disable-slash-commands"],
        &workspace,
        (120, 40),
        &steps,
        &[],
    );
    let mut slash = blank(31..=35);
    slash.extend(composer_rows((120, 40), "/"));
    assert_rows(capture.screen("slash"), &slash, "no menu");
    let help = [
        (34, String::new()),
        (35, "  No commands match \"/help\"".into()),
        (37, "❯\u{a0}/help".into()),
    ];
    assert_rows(capture.screen("help"), &help, "/help is unknown");
    let enter = [
        (6, "∷ Unknown command: /help".into()),
        (37, "❯\u{a0}".into()),
    ];
    assert_rows(capture.screen("enter"), &enter, "/help enter");
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn clipped_transcript_above_a_file_permission_panel() {
    use serde_json::{json, Value};

    let fixture = common::fixture("authorization/write-over-and-edit-failures-120x40.json");
    let turns = &fixture["steps"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings("{\"theme\":\"auto\"}\n");
    let existing = ws.join("existing.txt");
    let multi = ws.join("multi.txt");
    fs::write(&existing, "old line\n").unwrap();
    fs::write(&multi, "x = 1\nx = 1\n").unwrap();

    let call = |n: usize, tool: &str, input: Value| {
        let id = format!("toolu_c08_0814{n:02}");
        tool_use_script(&format!("msg_{id}"), &id, tool, &input.to_string())
    };
    let missing = json!({"file_path": multi, "old_string": "absent text", "new_string": "y = 2"});
    let mut edit = json!({"file_path": multi, "old_string": "x = 1", "new_string": "x = 2"});
    let ambiguous = call(5, "Edit", edit.clone());
    edit["replace_all"] = json!(true);
    let write = json!({"file_path": existing, "content": "new line\n"});
    let scripts = [
        call(1, "Read", json!({"file_path": existing})),
        call(2, "Write", write),
        text_script("msg_write", "Write done."),
        call(3, "Read", json!({"file_path": multi})),
        call(4, "Edit", missing),
        ambiguous,
        call(6, "Edit", edit),
        text_script("msg_edit", "Edits done."),
    ];
    let root = probe.dir("mock");
    let model = "claude-opus-5-5";
    let mut args = vec!["--target-model".to_owned(), model.to_owned()];
    for (index, script) in scripts.iter().enumerate() {
        let path = root.join(format!("queue-{index}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &args);
    let steps = [
        composer(),
        text("replace", turns[0]["input"]["text"].str()),
        keys("send", &["Enter"]),
        wait_for("overwrite", turns[0]["rows"]["34"].str()),
        keys("approve write", &["Enter"]),
        wait_for("written", "● Write done."),
        text("fix", turns[2]["input"]["text"].str()),
        keys("submit", &["Enter"]),
        wait_for("edit", turns[2]["rows"]["34"].str()),
        keys("approve edit", &["Enter"]),
        wait_for("edited", "● Edits done."),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", model.to_owned()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    // discovery/scrolled-transcript-top-row-{120x40,80x24}.json, observed.rowZero:
    // only the last row of the first Read is in view. Keep its space above the Write.
    assert_eq!(row(capture.screen("edit"), 0), "");
    for (label, step, rows) in [
        ("overwrite", 0, &[8, 26][..]),
        ("edit", 2, &[1, 2, 11, 13, 15, 18, 24, 34][..]),
        ("edited", 3, &[2, 4, 6, 25, 32][..]),
    ] {
        for &at in rows {
            let key = at.to_string();
            let expected = turns[step]["rows"][key.as_str()].str();
            assert_eq!(row(capture.screen(label), at), expected, "{label} row {at}");
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn user_and_project_commands_in_the_menu() {
    // fixtures/discovery/user-commands-120x40.json and project-commands-120x40.json, with
    // Ryuzi's own folders (ADR 0004, ADR 0005).
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let user = probe.profile.join("commands");
    let project = workspace.join(".ryuzi").join("commands");
    let files = [
        (user.join("aaa-probe.md"), "---\ndescription: Probe command whose name sorts first\n---\nSay hello.\n"),
        (user.join("deploy.md"), "---\ndescription: Deploy the probe build to a target\nargument-hint: \"[environment] [--dry-run]\"\n---\nDeploy the probe build to $ARGUMENTS.\n"),
        (user.join("zz-plain.md"), "Summarize the probe notes in one paragraph.\n\nKeep it short.\n"),
        (user.join("review-pr.md"), "---\ndescription: Review a pull request (user copy)\n---\nUser copy: review pull request $ARGUMENTS.\n"),
        (project.join("review-pr.md"), "---\ndescription: Review a pull request (project copy)\nargument-hint: \"<pr-number>\"\n---\nProject copy: review pull request $ARGUMENTS.\n"),
        (project.join("frontend").join("component.md"), "---\ndescription: Scaffold a frontend component\nargument-hint: \"<name>\"\n---\nScaffold the component $ARGUMENTS.\n"),
        (project.join("frontend").join("forms").join("field.md"), "---\ndescription: Add a form field\n---\nAdd the form field $ARGUMENTS.\n"),
        (project.join("build.md"), "Build the probe workspace.\n"),
    ];
    for (path, content) in &files {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    // The longest name is now '/frontend:forms:field', 21 cells.
    let column = 28;
    let user_rows = [
        entry(false, "/usage", described("/usage"), column),
        entry(false, "/workflows", described("/workflows"), column),
        entry(
            true,
            "/aaa-probe",
            "Probe command whose name sorts first (user)",
            column,
        ),
        entry(
            false,
            "/deploy",
            "Deploy the probe build to a target (user)",
            column,
        ),
        entry(
            false,
            "/review-pr",
            "Review a pull request (user copy) (user)",
            column,
        ),
    ];
    let user_rows = from(31, &user_rows);
    let project_rows = [
        entry(
            false,
            "/review-pr",
            "Review a pull request (user copy) (user)",
            column,
        ),
        entry(
            false,
            "/zz-plain",
            "Summarize the probe notes in one paragraph. (user)",
            column,
        ),
        entry(
            true,
            "/build",
            "Build the probe workspace. (project)",
            column,
        ),
        entry(
            false,
            "/frontend:component",
            "Scaffold a frontend component (project)",
            column,
        ),
        entry(
            false,
            "/frontend:forms:field",
            "Add a form field (project)",
            column,
        ),
    ];
    let project_rows = from(31, &project_rows);
    let dep = [
        (34, String::new()),
        (
            35,
            entry(
                true,
                "/deploy",
                "Deploy the probe build to a target (user)",
                column,
            ),
        ),
    ];
    let dep_tab = [(37, "❯\u{a0}/deploy  [environment] [--dry-run]".into())];
    let zz = [(
        35,
        entry(
            true,
            "/zz-plain",
            "Summarize the probe notes in one paragraph. (user)",
            column,
        ),
    )];
    let front = [
        (33, String::new()),
        (
            34,
            entry(
                true,
                "/frontend:component",
                "Scaffold a frontend component (project)",
                column,
            ),
        ),
        (
            35,
            entry(
                false,
                "/frontend:forms:field",
                "Add a form field (project)",
                column,
            ),
        ),
    ];
    let front_tab = [(37, "❯\u{a0}/frontend:component  <name>".into())];
    let frontend_f = [
        (
            34,
            entry(
                true,
                "/frontend:forms:field",
                "Add a form field (project)",
                column,
            ),
        ),
        (
            35,
            entry(
                false,
                "/frontend:component",
                "Scaffold a frontend component (project)",
                column,
            ),
        ),
    ];
    let rev = [
        (34, String::new()),
        (
            35,
            entry(
                true,
                "/review-pr",
                "Review a pull request (user copy) (user)",
                column,
            ),
        ),
    ];
    let rev_tab = [(37, "❯\u{a0}/review-pr".into())];
    let mut closed = blank(31..=35);
    closed.extend(composer_rows((120, 40), "/"));
    // The footer names its shortcuts only under an empty draft.
    let empty = [(39, DEFAULT_FOOTER.to_owned())];
    let mut steps = vec![composer(), text("open", "/")];
    for (step, rows) in [
        (keys("user", &["Down"; 59]), &user_rows[..]),
        (keys("project", &["Down"; 4]), &project_rows),
        (keys("esc", &["Esc"]), &closed),
        (keys("emptied", &["Backspace"]), &empty),
        (text("dep", "/dep"), &dep),
        (keys("dep tab", &["Tab"]), &dep_tab),
        (keys("dep cleared", &["Backspace"; 8]), &empty),
        (text("zz", "/zz"), &zz),
        (keys("zz cleared", &["Backspace"; 3]), &empty),
        (text("front", "/front"), &front),
        (keys("front tab", &["Tab"]), &front_tab),
        (keys("front cleared", &["Backspace"; 20]), &empty),
        (text("frontend f", "/frontend:f"), &frontend_f),
        (keys("frontend f cleared", &["Backspace"; 11]), &empty),
        (text("rev", "/rev"), &rev),
        (keys("rev tab", &["Tab"]), &rev_tab),
    ] {
        steps.extend(drawn_rows(step, rows, 40));
    }
    steps.push(keys("exit", &["Ctrl+C", "Ctrl+C"]));
    steps.push(wait_exit("exited"));
    let capture = probe.launch(&workspace, (120, 40), &steps);
    assert_rows(capture.screen("user"), &user_rows, "user commands");
    assert_rows(capture.screen("project"), &project_rows, "project commands");
    assert_rows(capture.screen("dep"), &dep, "/dep");
    assert_rows(capture.screen("dep tab"), &dep_tab, "/dep tab");
    assert_drawn_cursor(capture.screen("dep tab"), 37, 10, "/dep tab");
    assert_rows(capture.screen("zz"), &zz, "/zz");
    assert_rows(capture.screen("front"), &front, "/front");
    assert_rows(capture.screen("front tab"), &front_tab, "/front tab");
    assert_rows(capture.screen("frontend f"), &frontend_f, "/frontend:f");
    assert_rows(capture.screen("rev"), &rev, "/rev keeps the user copy");
    assert_rows(capture.screen("rev tab"), &rev_tab, "/rev tab");
    assert_drawn_cursor(capture.screen("rev tab"), 37, 13, "/rev tab");
    probe.assert_no_provider_request();
}

/// The workspace of fixtures/discovery/mention-list-80x24.json and file-mention.json.
fn mention_workspace(workspace: &Path) {
    let files = [
        (
            "README.md",
            "# Probe workspace\n\nMention probe readme line.\n",
        ),
        ("notes.txt", "probe notes\n"),
        ("secret.log", "secret probe line\n"),
        (".gitignore", "secret.log\n"),
        ("src/lib.rs", "pub fn probe() {}\n"),
        ("src/app/main.rs", "fn main() {}\n"),
        ("src/app/util.rs", "pub fn util() {}\n"),
        ("docs/guide.md", "# Guide\n"),
    ];
    for (name, content) in files {
        let path = workspace.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// The rows of an @ list of `paths` on the five rows ending at `bottom`, bottom-aligned.
fn list(bottom: usize, paths: &[&str], selected: Option<usize>) -> Vec<(usize, String)> {
    let mut rows = blank(bottom - 4..=bottom);
    let first = bottom + 1 - paths.len();
    for (index, path) in paths.iter().enumerate() {
        rows[first - (bottom - 4) + index].1 = mention(Some(index) == selected, path);
    }
    rows
}

/// Requires the two tied rows to hold `tied` in either order.
fn assert_tied(capture: &Capture, label: &str, rows: [usize; 2], tied: [&str; 2]) {
    let mut shown = [
        row(capture.screen(label), rows[0]),
        row(capture.screen(label), rows[1]),
    ];
    shown.sort();
    let mut expected = tied.map(|path| mention(false, path));
    expected.sort();
    assert_eq!(shown, expected, "{label}: tied rows");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_mention_list_outside_git() {
    // fixtures/discovery/mention-list-80x24.json.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    mention_workspace(&workspace);
    let steps = [
        composer(),
        text("at", "@"),
        keys("down6", &["Down"; 6]),
        keys("down7", &["Down"]),
        keys("esc", &["Esc"]),
        keys("emptied", &["Backspace"]),
        text("sec", "look at @sec"),
        keys("sec esc", &["Esc"]),
        keys("sec cleared", &["Backspace"; 12]),
        text("src", "@src"),
        keys("src down", &["Down"; 2]),
        keys("src tab", &["Tab"]),
        keys("src esc", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (80, 24), &steps);
    let top = [
        ".gitignore",
        "docs\\",
        "notes.txt",
        "README.md",
        "secret.log",
        "src\\",
    ];
    let mut at = list(19, &top[..5], None);
    at.extend(composer_rows((80, 24), "@"));
    assert_rows(capture.screen("at"), &at, "bare @");
    assert_drawn_cursor(capture.screen("at"), 21, 3, "bare @");
    assert_rows(
        capture.screen("down6"),
        &list(19, &top[1..], Some(4)),
        "down 6",
    );
    assert_rows(
        capture.screen("down7"),
        &list(19, &top[..5], Some(0)),
        "wraps",
    );
    let mut closed = blank(15..=19);
    closed.extend(composer_rows((80, 24), "@"));
    assert_rows(capture.screen("esc"), &closed, "esc");
    let sec = [(18, String::new()), (19, mention(false, "secret.log"))];
    assert_rows(
        capture.screen("sec"),
        &sec,
        "outside git the ignored file is offered",
    );
    assert_drawn_cursor(capture.screen("sec"), 21, 14, "sec");
    assert_rows(capture.screen("sec esc"), &blank(15..=19), "sec esc");
    let head = [
        (15, mention(false, "src\\")),
        (16, mention(false, "src\\app\\")),
        (17, mention(false, "src\\lib.rs")),
    ];
    assert_rows(capture.screen("src"), &head, "@src");
    assert_tied(
        &capture,
        "src",
        [18, 19],
        ["src\\app\\main.rs", "src\\app\\util.rs"],
    );
    let tab = [
        (15, mention(false, "src\\")),
        (16, mention(true, "src\\app\\")),
        (17, mention(false, "src\\lib.rs")),
        (21, "❯\u{a0}@src\\".into()),
    ];
    assert_rows(
        capture.screen("src tab"),
        &tab,
        "tab inserts the common prefix",
    );
    assert_drawn_cursor(capture.screen("src tab"), 21, 7, "src tab");
    let mut esc = blank(15..=19);
    esc.extend(composer_rows((80, 24), "@src\\"));
    assert_rows(capture.screen("src esc"), &esc, "src esc");
    assert_profile(&probe, &[], "mention list");

    // fixtures/discovery/mention-file-kinds-120x40.json outside git.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    fs::write(workspace.join("README.md"), "# Kinds workspace\n").unwrap();
    fs::write(workspace.join(".gitignore"), "ignored.log\n").unwrap();
    fs::write(workspace.join("ignored.log"), "ignored probe line\n").unwrap();
    let mut blob = vec![0u8, 1, 2, 3];
    blob.extend_from_slice(b"probe");
    for _ in 0..8 {
        blob.extend_from_slice(&[0x00, 0xff, 0xfe, 0x0a]);
    }
    fs::write(workspace.join("blob.bin"), blob).unwrap();
    let big: String = (0..3000)
        .map(|n| format!("big probe line {n:05} {}\n", "x".repeat(78)))
        .collect();
    fs::write(workspace.join("big.txt"), big).unwrap();
    fs::write(workspace.join("empty.txt"), "").unwrap();
    fs::create_dir(workspace.join("folder")).unwrap();
    fs::write(workspace.join("folder").join("a.txt"), "a\n").unwrap();
    fs::write(workspace.join("folder").join("b.txt"), "b\n").unwrap();
    let mut steps = vec![composer(), text("at", "@"), keys("down8", &["Down"; 8])];
    steps.push(keys("at cleared", &["Esc", "Backspace"]));
    for (label, query) in [
        ("ign", "@ign"),
        ("blob", "@blob"),
        ("big", "@big"),
        ("empty", "@empty"),
        ("fold", "@fold"),
    ] {
        steps.push(text(label, query));
        let cleared = format!("{label} cleared");
        steps.push(keys(&cleared, &vec!["Backspace"; query.len()]));
    }
    steps.push(keys("exit", &["Ctrl+C", "Ctrl+C"]));
    steps.push(wait_exit("exited"));
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let top = [".gitignore", "big.txt", "blob.bin", "empty.txt", "folder\\"];
    assert_rows(capture.screen("at"), &list(35, &top, None), "kinds @");
    let wrapped = [".gitignore", "big.txt", "blob.bin", "empty.txt", "folder\\"];
    assert_rows(
        capture.screen("down8"),
        &list(35, &wrapped, Some(0)),
        "seven, then wraps",
    );
    let ign = list(35, &["ignored.log", ".gitignore"], None);
    assert_rows(capture.screen("ign"), &ign, "@ign");
    for (label, path) in [
        ("blob", "blob.bin"),
        ("big", "big.txt"),
        ("empty", "empty.txt"),
    ] {
        assert_rows(capture.screen(label), &list(35, &[path], None), label);
    }
    assert_rows(
        capture.screen("fold"),
        &[(33, mention(false, "folder\\"))],
        "@fold",
    );
    assert_tied(
        &capture,
        "fold",
        [34, 35],
        ["folder\\a.txt", "folder\\b.txt"],
    );
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_mention_list_for_a_folder_a_line_range_and_a_spaced_path() {
    // fixtures/discovery/mention-breadth-120x40.json, the list rows before each submission, in
    // one launch: what each submission sends is checked by
    // a_submitted_mention_of_a_folder_a_line_range_a_spaced_path_and_an_outside_file.
    let probe = Probe::new();
    let run = probe.dir("run");
    let workspace = probe.dir("run/ws");
    probe.seed_profile(&[&workspace]);
    let notes: String = (1..=6).map(|n| format!("note line {n}\n")).collect();
    let files = [
        ("README.md", "# Probe workspace\n".to_string()),
        ("notes.txt", notes),
        ("secret.log", "secret probe line\n".into()),
        (".gitignore", "secret.log\n".into()),
        ("src/lib.rs", "pub fn probe() {}\n".into()),
        ("src/app/main.rs", "fn main() {}\n".into()),
        ("src/app/util.rs", "pub fn util() {}\n".into()),
        ("docs/guide.md", "# Guide\n".into()),
        ("my notes.txt", "spaced line one\nspaced line two\n".into()),
    ];
    for (name, content) in &files {
        let path = workspace.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    fs::write(
        run.join("outside.txt"),
        "outside line one\noutside line two\n",
    )
    .unwrap();
    let steps = [
        composer(),
        text("src", "look at @src"),
        keys("src down", &["Down"]),
        keys("src enter", &["Enter"]),
        text("src please", "please"),
        keys("src cleared", &["Backspace"; 22]),
        text("range", "look at @notes.txt#L2-4 please"),
        keys("range cleared", &["Backspace"; 30]),
        text("my", "look at @my"),
        keys("my down", &["Down"]),
        keys("my enter", &["Enter"]),
        text("my please", "please"),
        keys("my cleared", &["Backspace"; 31]),
        text("outside", "look at @..\\outside.txt please"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let head = [
        (31, mention(false, "src\\")),
        (32, mention(false, "src\\app\\")),
        (33, mention(false, "src\\lib.rs")),
        (37, "❯\u{a0}look at @src".to_string()),
    ];
    assert_rows(capture.screen("src"), &head, "look at @src");
    assert_drawn_cursor(capture.screen("src"), 37, 14, "look at @src");
    assert_tied(
        &capture,
        "src",
        [34, 35],
        ["src\\app\\main.rs", "src\\app\\util.rs"],
    );
    assert_rows(
        capture.screen("src down"),
        &[(31, mention(true, "src\\"))],
        "src down",
    );
    assert_tied(
        &capture,
        "src down",
        [34, 35],
        ["src\\app\\main.rs", "src\\app\\util.rs"],
    );
    // Enter on a folder inserts its path, ending with '\', and one space.
    let mut entered = blank(31..=35);
    entered.extend(composer_rows((120, 40), "look at @src\\"));
    assert_rows(capture.screen("src enter"), &entered, "src enter");
    assert_drawn_cursor(capture.screen("src enter"), 37, 16, "src enter");
    assert_rows(
        capture.screen("src please"),
        &[(37, "❯\u{a0}look at @src\\ please".to_string())],
        "src please",
    );
    // Typed in one write, the list closes at the space.
    let mut range = blank(31..=35);
    range.extend(composer_rows((120, 40), "look at @notes.txt#L2-4 please"));
    assert_rows(capture.screen("range"), &range, "line range");
    assert_drawn_cursor(capture.screen("range"), 37, 32, "line range");
    let mut my = blank(31..=34);
    my.push((35, mention(false, "my notes.txt")));
    my.push((37, "❯\u{a0}look at @my".into()));
    assert_rows(capture.screen("my"), &my, "look at @my");
    assert_drawn_cursor(capture.screen("my"), 37, 13, "look at @my");
    assert_rows(
        capture.screen("my down"),
        &[(35, mention(true, "my notes.txt"))],
        "my down",
    );
    // A path that holds a space is inserted in double quotes, then one space.
    let mut quoted = blank(31..=35);
    quoted.extend(composer_rows((120, 40), "look at @\"my notes.txt\""));
    assert_rows(capture.screen("my enter"), &quoted, "my enter");
    assert_drawn_cursor(capture.screen("my enter"), 37, 26, "my enter");
    assert_rows(
        capture.screen("my please"),
        &[(37, "❯\u{a0}look at @\"my notes.txt\" please".to_string())],
        "my please",
    );
    let mut outside = blank(31..=35);
    outside.extend(composer_rows((120, 40), "look at @..\\outside.txt please"));
    assert_rows(capture.screen("outside"), &outside, "outside the workspace");
    assert_drawn_cursor(capture.screen("outside"), 37, 32, "outside the workspace");
    assert_profile(&probe, &[], "mention breadth");
    probe.assert_no_provider_request();
}

/// How Ryuzi's reminders of a mention's call and result start (ADR 0025: its wording is Ryuzi's
/// own), and its attribution and git context reminders.
const READ_CALL: &str = "<system-reminder>\nThe Read tool was called with this input: ";
const READ_RESULT: &str = "<system-reminder>\nThe Read tool returned:\n";
const BASH_CALL: &str = "<system-reminder>\nThe Bash tool was called with this input: ";
const BASH_RESULT: &str = "<system-reminder>\nThe Bash tool returned:\n";
const ATTRIBUTION: &str = "<system-reminder>\nCommit and pull request attribution:";
const GIT_CONTEXT: &str = "<system-reminder>\nThe repository as it was when this conversation \
                           started";
/// What the Read tool returns for an empty file, in Ryuzi's words.
const EMPTY_FILE: &str =
    "<system-reminder>Warning: the file exists but the contents are empty.</system-reminder>";

/// What a submitted mention attaches: the call's reminder, the start of its result's reminder,
/// the tool's input as compact JSON and its result.
struct Attached {
    call: &'static str,
    result: &'static str,
    input: String,
    output: String,
}

impl Attached {
    fn read(input: String, output: &str) -> Attached {
        Attached {
            call: READ_CALL,
            result: READ_RESULT,
            input,
            output: output.to_owned(),
        }
    }
}

/// A prompt submitted in the shell, launched in `workspace` with the mock Provider answering 'ok'
/// and `extra` in its environment: the screen rows once the reply is drawn, and the one request
/// the prompt sent.
fn submit(
    probe: &Probe,
    workspace: &Path,
    prompt: &str,
    mut extra: Vec<(&'static str, String)>,
) -> (Vec<String>, Json) {
    probe.write_settings("{\"model\": \"claude-opus-5-5\"}\n");
    let mock = MockProvider::start(&probe.dir("mock"), "ok");
    extra.push(("ANTHROPIC_BASE_URL", mock.base_url()));
    let steps = [
        composer(),
        sleep("idle", 1000),
        text("prompt", prompt),
        keys("send", &["Enter"]),
        wait_for("reply", "● ok"),
        sleep("replied", 1500),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], workspace, (120, 40), &steps, &extra);
    let screen = capture.screen("replied");
    let rows = (0..40).map(|index| row(screen, index)).collect();
    let mut bodies: Vec<Json> = mock
        .log()
        .iter()
        .filter(|record| record["type"].str() == "request")
        .map(|record| Json::parse(record["bodyUtf8"].str()))
        .collect();
    assert_eq!(bodies.len(), 1, "{prompt}: one request");
    probe.assert_no_provider_request();
    (rows, bodies.remove(0))
}

/// What each block of a request's message is: `git`, `attribution`, `read result`, `bash
/// result`, or the text itself.
fn mention_kinds(message: &Json) -> Vec<String> {
    message["content"]
        .array()
        .iter()
        .map(|block| {
            let text = block["text"].str();
            let kind = [
                (GIT_CONTEXT, "git"),
                (ATTRIBUTION, "attribution"),
                (READ_RESULT, "read result"),
                (BASH_RESULT, "bash result"),
            ]
            .into_iter()
            .find(|(start, _)| text.starts_with(start))
            .map_or(text, |(_, kind)| kind);
            kind.to_owned()
        })
        .collect()
}

/// Checks a submitted mention against the fixture's transcript rows and request: the prompt's
/// echo on row 6, the attachment's `shown` row under it, if any, and the reply after a blank row;
/// the call in a user message of its own, a string, then its result before the git context
/// reminder, when `git` holds its status, the attribution reminder and the prompt, unchanged;
/// and the environment message last, which says whether the workspace is a repository and opens
/// with `notice`, when given.
fn assert_submitted(
    (rows, body): &(Vec<String>, Json),
    prompt: &str,
    shown: Option<&str>,
    attached: Option<Attached>,
    git: Option<&str>,
    notice: Option<&[&str]>,
) {
    let mut wanted = vec![(6, format!("❯ {prompt}"))];
    match shown {
        Some(shown) => wanted.extend([
            (7, format!("  ⎿ \u{a0}{shown}")),
            (8, String::new()),
            (9, "● ok".to_owned()),
        ]),
        None => wanted.extend([(7, String::new()), (8, "● ok".to_owned())]),
    }
    for (index, text) in &wanted {
        assert_eq!(&rows[*index], text, "{prompt}: row {index}: {rows:#?}");
    }
    let messages = body["messages"].array();
    let roles: Vec<&str> = messages
        .iter()
        .map(|message| message["role"].str())
        .collect();
    let mut kinds = Vec::new();
    let opening = match &attached {
        Some(attached) => {
            assert_eq!(roles, ["user", "user", "system"], "{prompt}");
            assert_eq!(
                messages[0]["content"].str(),
                format!("{}{}\n</system-reminder>", attached.call, attached.input),
                "{prompt}"
            );
            let result = &messages[1]["content"].array()[0]["text"];
            assert_eq!(
                result.str(),
                format!("{}{}\n</system-reminder>", attached.result, attached.output),
                "{prompt}"
            );
            kinds.push(match attached.result {
                READ_RESULT => "read result",
                _ => "bash result",
            });
            &messages[1]
        }
        None => {
            assert_eq!(roles, ["user", "system"], "{prompt}");
            &messages[0]
        }
    };
    if git.is_some() {
        kinds.push("git");
    }
    kinds.extend(["attribution", prompt]);
    assert_eq!(mention_kinds(opening), kinds, "{prompt}");
    if let Some(status) = git {
        let block = opening["content"]
            .array()
            .iter()
            .find(|block| block["text"].str().starts_with(GIT_CONTEXT))
            .unwrap();
        let text = block["text"].str();
        assert!(text.contains("Current branch: master\n"), "{text}");
        assert!(text.contains(&format!("Status:\n{status}\n")), "{text}");
    }
    let environment = messages.last().unwrap()["content"].array()[0]["text"].str();
    let repository = format!(" - Is a git repository: {}", git.is_some());
    assert!(
        environment.lines().any(|line| line == repository),
        "{prompt}: {environment}"
    );
    match notice {
        Some(parts) => {
            let (first, rest) = environment.split_once("\n\n").unwrap();
            for part in parts {
                assert!(first.contains(part), "{prompt}: {first}");
            }
            assert!(rest.starts_with("# Environment"), "{prompt}: {rest}");
        }
        None => assert!(environment.starts_with("# Environment"), "{environment}"),
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_submitted_mention_attaches_the_file_outside_and_inside_git() {
    // fixtures/discovery/mention-submit-120x40.json, the submission of each launch 2: the Read
    // row under the prompt, and the Read call and result before the prompt.
    let prompt = "look at @README.md please";
    let readme = "1\t# Probe workspace\n2\t\n3\tMention probe readme line.\n4\t";
    let status =
        "A  .gitignore\nA  README.md\nA  docs/guide.md\nA  notes.txt\nA  src/app/main.rs\n\
                  A  src/app/util.rs\nA  src/lib.rs";
    for repository in [false, true] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        mention_workspace(&workspace);
        let extra = match repository {
            true => {
                git(&probe, &workspace, &["init", "-q", "-b", "master"]);
                git(&probe, &workspace, &["add", "-A"]);
                with_git(&probe)
            }
            false => Vec::new(),
        };
        let submitted = submit(&probe, &workspace, prompt, extra);
        let path = workspace.join("README.md").display().to_string();
        assert_submitted(
            &submitted,
            prompt,
            Some("Read README.md (3 lines)"),
            Some(Attached::read(
                format!("{{\"file_path\":{}}}", quote(&path)),
                readme,
            )),
            repository.then_some(status),
            None,
        );
        if repository {
            assert_no_ssh(&probe);
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_submitted_mention_of_a_folder_a_line_range_a_spaced_path_and_an_outside_file() {
    // fixtures/discovery/mention-breadth-120x40.json, launches 2 to 5, each in a fresh launch:
    // a folder is listed through a Bash call, a line range is read from its first line for its
    // count, a quoted path is read without its quotes, and a file outside the workspace is read
    // and shown as typed.
    let notes: String = (1..=6).map(|n| format!("note line {n}\n")).collect();
    let workspace_of = |probe: &Probe| {
        let run = probe.dir("run");
        let workspace = probe.dir(r"run\ws");
        probe.seed_profile(&[&workspace]);
        mention_workspace(&workspace);
        fs::write(workspace.join("notes.txt"), &notes).unwrap();
        fs::write(
            workspace.join("my notes.txt"),
            "spaced line one\nspaced line two\n",
        )
        .unwrap();
        fs::write(
            run.join("outside.txt"),
            "outside line one\noutside line two\n",
        )
        .unwrap();
        (run, workspace)
    };

    let probe = Probe::new();
    let (_, workspace) = workspace_of(&probe);
    let prompt = "look at @src\\ please";
    let src = workspace.join("src").display().to_string();
    let input = format!(
        "{{\"command\":{},\"description\":{}}}",
        quote(&format!("ls '{src}'")),
        quote(&format!("Lists files in {src}"))
    );
    let folder = Attached {
        call: BASH_CALL,
        result: BASH_RESULT,
        input,
        output: "app\nlib.rs".to_owned(),
    };
    let submitted = submit(&probe, &workspace, prompt, Vec::new());
    let shown = Some("Listed directory src\\");
    assert_submitted(&submitted, prompt, shown, Some(folder), None, None);

    let probe = Probe::new();
    let (_, workspace) = workspace_of(&probe);
    let prompt = "look at @notes.txt#L2-4 please";
    let path = quote(&workspace.join("notes.txt").display().to_string());
    let range = Attached::read(
        format!("{{\"file_path\":{path},\"offset\":2,\"limit\":3}}"),
        "2\tnote line 2\n3\tnote line 3\n4\tnote line 4",
    );
    let submitted = submit(&probe, &workspace, prompt, Vec::new());
    let shown = Some("Read notes.txt (3 lines)");
    assert_submitted(&submitted, prompt, shown, Some(range), None, None);

    let probe = Probe::new();
    let (_, workspace) = workspace_of(&probe);
    let prompt = "look at @\"my notes.txt\" please";
    let path = quote(&workspace.join("my notes.txt").display().to_string());
    let spaced = Attached::read(
        format!("{{\"file_path\":{path}}}"),
        "1\tspaced line one\n2\tspaced line two\n3\t",
    );
    let submitted = submit(&probe, &workspace, prompt, Vec::new());
    let shown = Some("Read my notes.txt (2 lines)");
    assert_submitted(&submitted, prompt, shown, Some(spaced), None, None);

    let probe = Probe::new();
    let (run, workspace) = workspace_of(&probe);
    let prompt = "look at @..\\outside.txt please";
    let path = quote(&run.join("outside.txt").display().to_string());
    let outside = Attached::read(
        format!("{{\"file_path\":{path}}}"),
        "1\toutside line one\n2\toutside line two\n3\t",
    );
    let submitted = submit(&probe, &workspace, prompt, Vec::new());
    let shown = Some("Read ..\\outside.txt (2 lines)");
    assert_submitted(&submitted, prompt, shown, Some(outside), None, None);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_submitted_mention_of_a_binary_large_empty_or_missing_file() {
    // fixtures/context/file-mentions-print.json's shapes in the shell, with the rows of
    // fixtures/discovery/mention-file-kinds-120x40.json outside git: a binary or missing file
    // attaches nothing and draws no row; a file over the Read limit is only referenced, with a
    // notice opening the environment message; an empty file is read, and its result is the Read
    // tool's empty-file warning.
    let workspace_of = |probe: &Probe| {
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut blob = vec![0u8, 1, 2, 3];
        blob.extend_from_slice(b"probe");
        for _ in 0..8 {
            blob.extend_from_slice(&[0x00, 0xff, 0xfe, 0x0a]);
        }
        fs::write(workspace.join("blob.bin"), blob).unwrap();
        let big: String = (0..3000)
            .map(|n| format!("big probe line {n:05} {}\n", "x".repeat(78)))
            .collect();
        assert_eq!(big.len(), 300_000);
        fs::write(workspace.join("big.txt"), big).unwrap();
        fs::write(workspace.join("empty.txt"), "").unwrap();
        workspace
    };

    for prompt in ["look at @blob.bin please", "look at @nosuch.txt please"] {
        let probe = Probe::new();
        let workspace = workspace_of(&probe);
        let submitted = submit(&probe, &workspace, prompt, Vec::new());
        assert_submitted(&submitted, prompt, None, None, None, None);
    }

    let probe = Probe::new();
    let workspace = workspace_of(&probe);
    let prompt = "look at @big.txt please";
    let submitted = submit(&probe, &workspace, prompt, Vec::new());
    let big = workspace.join("big.txt").display().to_string();
    assert_submitted(
        &submitted,
        prompt,
        Some("Referenced big.txt (not read: too large, 293KB)"),
        None,
        None,
        Some(&[&big, "(293KB)"]),
    );

    let probe = Probe::new();
    let workspace = workspace_of(&probe);
    let prompt = "look at @empty.txt please";
    let path = quote(&workspace.join("empty.txt").display().to_string());
    let empty = Attached::read(format!("{{\"file_path\":{path}}}"), EMPTY_FILE);
    let submitted = submit(&probe, &workspace, prompt, Vec::new());
    let shown = Some("Read empty.txt (1 line)");
    assert_submitted(&submitted, prompt, shown, Some(empty), None, None);
}

/// The folder that holds git, from this process's PATH.
fn git_folder() -> PathBuf {
    let path = env::var_os("PATH").expect("PATH");
    env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

/// Runs git in `dir` with a probe-local home and no system configuration.
fn git(probe: &Probe, dir: &Path, args: &[&str]) {
    let status = Command::new(git_folder().join("git.exe"))
        .args(args)
        .current_dir(dir)
        .env("HOME", &probe.home)
        .env("USERPROFILE", &probe.home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_DATE", "2026-12-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-12-01T00:00:00Z")
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?}");
}

fn commit_all(probe: &Probe, dir: &Path, message: &str) {
    git(probe, dir, &["add", "-A"]);
    git(probe, dir, &["commit", "-q", "-m", message]);
}

fn init_repository(probe: &Probe, dir: &Path) {
    git(probe, dir, &["init", "-q", "-b", "master"]);
    git(probe, dir, &["config", "user.name", "Probe User"]);
    git(
        probe,
        dir,
        &["config", "user.email", "probe@example.invalid"],
    );
}

/// PATH with git on it, as the git fixtures ran, behind the git egress guard: git may use only
/// file remotes and never prompts, and its ssh command is a stub that logs its arguments to
/// `ssh.log` in the probe's `guard` folder and fails. [`assert_no_ssh`] checks the log.
fn with_git(probe: &Probe) -> Vec<(&'static str, String)> {
    let guard = probe.dir("guard");
    let stub = guard.join("ssh-stub.sh");
    let log = forward(&guard.join("ssh.log"));
    fs::write(
        &stub,
        format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{log}'\nexit 255\n"),
    )
    .unwrap();
    vec![
        (
            "PATH",
            format!(r"C:\Windows\System32;C:\Windows;{}", git_folder().display()),
        ),
        ("GIT_ALLOW_PROTOCOL", "file".into()),
        ("GIT_TERMINAL_PROMPT", "0".into()),
        ("GIT_SSH_COMMAND", format!("sh '{}'", forward(&stub))),
    ]
}

/// Fails if git ran the guard's ssh stub.
fn assert_no_ssh(probe: &Probe) {
    let log = probe.dir("guard").join("ssh.log");
    let logged = fs::read_to_string(&log).unwrap_or_default();
    assert!(logged.is_empty(), "git tried ssh: {logged}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_mention_list_in_git_workspaces() {
    // fixtures/discovery/mention-list-git-commits-120x40.json.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    mention_workspace(&workspace);
    init_repository(&probe, &workspace);
    commit_all(&probe, &workspace, "Add probe workspace");
    fs::write(workspace.join("docs/guide.md"), "# Guide\n\nMore.\n").unwrap();
    commit_all(&probe, &workspace, "Extend the guide");
    let steps = [
        composer(),
        text("at", "@"),
        keys("down8", &["Down"; 8]),
        keys("at cleared", &["Esc", "Backspace"]),
        text("sec", "@sec"),
        keys("sec cleared", &["Backspace"; 4]),
        text("app", "@app"),
        keys("app down", &["Down"; 3]),
        keys("app tab", &["Tab"]),
        keys("app cleared", &["Backspace"; 8]),
        text("src query", "@src"),
        wait_for("src", "+ src\\"),
        keys("src select", &["Down"]),
        wait_for("src down", "❯ + src\\"),
        keys("src tab", &["Tab"]),
        keys("src esc", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &with_git(&probe));
    assert_no_ssh(&probe);
    let top = [".git\\", ".gitignore", "docs\\", "notes.txt", "README.md"];
    assert_rows(capture.screen("at"), &list(35, &top, None), "git @");
    assert_rows(
        capture.screen("down8"),
        &list(35, &top, Some(0)),
        "git @ wraps",
    );
    let mut sec = blank(31..=35);
    sec.extend(composer_rows((120, 40), "@sec"));
    assert_rows(
        capture.screen("sec"),
        &sec,
        "the ignored file is not offered",
    );
    let app = ["src/app\\", "src/app/main.rs", "src/app/util.rs"];
    assert_rows(capture.screen("app"), &list(35, &app, None), "@app");
    let mut tab = list(35, &app, Some(2));
    tab.push((37, "❯\u{a0}@src/app".into()));
    assert_rows(capture.screen("app tab"), &tab, "@app tab");
    assert_drawn_cursor(capture.screen("app tab"), 37, 10, "@app tab");
    let src = [
        "src\\",
        "src/app\\",
        "src/lib.rs",
        "src/app/main.rs",
        "src/app/util.rs",
    ];
    assert_rows(capture.screen("src down"), &list(35, &src, Some(0)), "@src");
    let mut inserted = blank(31..=35);
    inserted.extend(composer_rows((120, 40), "@src\\"));
    assert_rows(
        capture.screen("src tab"),
        &inserted,
        "tab inserts the entry",
    );
    assert_drawn_cursor(capture.screen("src tab"), 37, 8, "src tab");
    let armed = [(35, ending_at(ESC_HINT, 118)), (37, "❯\u{a0}@src\\".into())];
    assert_rows(capture.screen("src esc"), &armed, "esc with no list arms");

    // fixtures/discovery/git-subfolder-and-worktree-120x40.json, the repository subfolder. The
    // @ index also holds each project command file by its absolute path, with every folder above
    // it, and such a path matches a query when the test root supplies the query's letters. So
    // the queries run in a repository without command files, whose rows are the fixture's under
    // any root (no relative path of a command file matches them), and the command files' own
    // rows in a second launch.
    let subfolder = |commands: bool| {
        let probe = Probe::new();
        let repo = probe.dir("run/repo");
        mention_workspace(&repo);
        let sub = repo.join("sub");
        let mut files = vec![
            (sub.join("sub-notes.txt"), "sub notes\n"),
            (sub.join("deep/leaf.rs"), "fn leaf() {}\n"),
        ];
        if commands {
            files.extend([
                (
                    repo.join(".ryuzi/commands/root-cmd.md"),
                    "---\ndescription: Root project command\n---\nRoot.\n",
                ),
                (
                    sub.join(".ryuzi/commands/sub-cmd.md"),
                    "---\ndescription: Sub project command\n---\nSub.\n",
                ),
            ]);
        }
        for (path, content) in &files {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        init_repository(&probe, &repo);
        commit_all(&probe, &repo, "Add probe workspace");
        probe.seed_profile(&[&repo, &sub]);
        (probe, sub)
    };
    let (probe, sub) = subfolder(true);
    let sub_cmd = [(
        35,
        entry(true, "/sub-cmd", "Sub project command (project)", COLUMN),
    )];
    let [sub_input, sub_drawn] = drawn_rows(text("sub", "/sub-c"), &sub_cmd, 40);
    let steps = [
        composer(),
        text("at", "@"),
        keys("at cleared", &["Esc", "Backspace"]),
        text("root", "/root-c"),
        keys("root cleared", &["Backspace"; 7]),
        sub_input,
        sub_drawn,
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &sub, (120, 40), &steps, &with_git(&probe));
    assert_no_ssh(&probe);
    let top = [".ryuzi\\", "deep\\", "sub-notes.txt"];
    assert_rows(capture.screen("at"), &list(35, &top, None), "subfolder @");
    let root = [(
        35,
        entry(true, "/root-cmd", "Root project command (project)", COLUMN),
    )];
    assert_rows(capture.screen("root"), &root, "the root's project command");
    assert_rows(
        capture.screen("sub"),
        &sub_cmd,
        "the subfolder's project command",
    );
    let (probe, sub) = subfolder(false);
    let steps = [
        composer(),
        text("query-read", "@READ"),
        wait_for("read", r"..\README.md"),
        keys("read cleared", &["Backspace"; 5]),
        text("leaf", "@leaf"),
        keys("leaf cleared", &["Backspace"; 5]),
        text("app", "@app"),
        keys("app down", &["Down"; 3]),
        keys("app tab", &["Tab"]),
        keys(
            "app cleared",
            &[["Esc"].as_slice(), &["Backspace"; 12]].concat(),
        ),
        text("notes", "@notes"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &sub, (120, 40), &steps, &with_git(&probe));
    assert_no_ssh(&probe);
    assert_rows(
        capture.screen("read"),
        &list(35, &["..\\README.md"], None),
        "@READ",
    );
    assert_rows(
        capture.screen("leaf"),
        &list(35, &["deep\\leaf.rs"], None),
        "@leaf",
    );
    let app = [
        "..\\src\\app\\",
        "..\\src\\app\\main.rs",
        "..\\src\\app\\util.rs",
    ];
    assert_rows(
        capture.screen("app"),
        &list(35, &app, None),
        "subfolder @app",
    );
    let mut tab = list(35, &app, Some(2));
    tab.push((37, "❯\u{a0}@..\\src\\app\\".into()));
    assert_rows(capture.screen("app tab"), &tab, "subfolder tab");
    assert_drawn_cursor(capture.screen("app tab"), 37, 14, "subfolder tab");
    let notes = list(35, &["..\\notes.txt", "sub-notes.txt"], None);
    assert_rows(capture.screen("notes"), &notes, "@notes");

    // The linked worktree, whose .git is a file. The worktree's own checkout of the command file
    // is the one Ryuzi reads and indexes by its absolute path, so the queries run in a worktree
    // without it, as in the subfolder above.
    let worktree = |command: bool| {
        let probe = Probe::new();
        let main = probe.dir("run/main");
        mention_workspace(&main);
        if command {
            let command = main.join(".ryuzi/commands/probe-cmd.md");
            fs::create_dir_all(command.parent().unwrap()).unwrap();
            fs::write(
                &command,
                "---\ndescription: Probe project command\n---\nSay the word probe.\n",
            )
            .unwrap();
        }
        init_repository(&probe, &main);
        commit_all(&probe, &main, "Add probe workspace");
        let wt = probe.dir("run").join("wt");
        git(
            &probe,
            &main,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "wt-branch",
                &wt.to_string_lossy(),
            ],
        );
        probe.seed_profile(&[&wt, &main]);
        (probe, wt)
    };
    let (probe, wt) = worktree(false);
    let app = list(
        35,
        &["src/app\\", "src/app/main.rs", "src/app/util.rs"],
        None,
    );
    let [app_input, app_drawn] = drawn_rows(text("app", "@app"), &app, 40);
    let steps = [
        composer(),
        app_input,
        app_drawn,
        keys("app cleared", &["Backspace"; 4]),
        text("read", "@READ"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &wt, (120, 40), &steps, &with_git(&probe));
    assert_no_ssh(&probe);
    assert_rows(capture.screen("app"), &app, "worktree @app");
    assert_rows(
        capture.screen("read"),
        &list(35, &["README.md"], None),
        "worktree @READ",
    );
    let (probe, wt) = worktree(true);
    let steps = [
        composer(),
        text("at", "@"),
        keys("at cleared", &["Esc", "Backspace"]),
        text("probe", "/probe-c"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &wt, (120, 40), &steps, &with_git(&probe));
    assert_no_ssh(&probe);
    let top = [".git", ".gitignore", ".ryuzi\\", "docs\\", "notes.txt"];
    assert_rows(capture.screen("at"), &list(35, &top, None), "worktree @");
    let probe_cmd = [(
        35,
        entry(
            true,
            "/probe-cmd",
            "Probe project command (project)",
            COLUMN,
        ),
    )];
    assert_rows(
        capture.screen("probe"),
        &probe_cmd,
        "the worktree's project command",
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn model_picker_in_the_classic_renderer() {
    let probe = Probe::new();
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    let mut steps = vec![
        composer(),
        common::shell::raw("command", "/model\r"),
        wait_for("picker", "Catalog unavailable"),
        keys("dismiss", &["Esc"]),
    ];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &workspace,
        (80, 24),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("HTTPS_PROXY", proxy.base_url()),
        ],
    );
    proxy.assert_opencode_tunnels(1);
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["path"].str(), "/v1/models");
    // classic-renderer-panels-80x24.json rows 4 and 5 follow a different transcript.
    let rows = capture.screen("picker")["rows"].strings();
    let title = rows
        .iter()
        .position(|r| r.trim_end() == "  Select model")
        .unwrap();
    assert_eq!(rows[title - 1], rule(80));
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_menu_and_mention_list_in_the_classic_renderer() {
    // fixtures/discovery/classic-renderer-120x40.json, launch 3.
    const CLASSIC: &str = "{\n  \"theme\": \"auto\",\n  \"tui\": \"default\"\n}\n";
    let classic: Vec<&str> = BUILT_INS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| *name != "/scroll-speed")
        .collect();
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC);
    fs::write(workspace.join("README.md"), "# Probe\n").unwrap();
    fs::write(workspace.join("notes.txt"), "notes\n").unwrap();
    fs::create_dir(workspace.join("src")).unwrap();
    fs::write(workspace.join("src").join("lib.rs"), "pub fn probe() {}\n").unwrap();
    let steps = [
        composer(),
        text("open", "/"),
        keys("up", &["Up"]),
        keys("down", &["Down"]),
        keys("esc", &["Esc"]),
        keys("emptied", &["Backspace"]),
        text("at", "look at @"),
        text("src", "src"),
        keys("tab", &["Tab"]),
        keys("tab esc", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    // Each entry takes one row, a longer description cut, as /deep-research's is in the recording.
    let listed = |names: &[&str], selected: usize| -> Vec<String> {
        (names.iter().enumerate())
            .map(|(index, name)| {
                let shown = cut(described(name), 120 - 2 - COLUMN);
                entry(index == selected, name, &shown, COLUMN)
            })
            .collect()
    };
    let mut open = vec![(5, rule(120)), (6, "❯\u{a0}/".to_string()), (7, rule(120))];
    open.extend(from(8, &listed(&classic[..19], 0)));
    let hidden = classic.len() - 19;
    open.push((27, format!("    ↓ {hidden} more")));
    assert_rows(capture.screen("open"), &open, "classic open");
    assert_drawn_cursor(capture.screen("open"), 6, 3, "classic open");
    let mut up = from(8, &listed(&classic[hidden..], 18));
    up.push((27, format!("    ↑ {hidden} more")));
    assert_rows(capture.screen("up"), &up, "classic up");
    assert_rows(capture.screen("down"), &open, "classic down");
    // Esc restores the draft footer (authorization/turn-keys-120x40.json, k-early-1).
    let closed = [
        (6, "❯\u{a0}/".to_string()),
        (7, rule(120)),
        (8, common::shell::DRAFT_FOOTER.into()),
    ];
    assert_rows(capture.screen("esc"), &closed, "classic esc");
    let at = [
        (6, "❯\u{a0}look at @".to_string()),
        (8, mention(false, "notes.txt")),
        (9, mention(false, "README.md")),
        (10, mention(false, "src\\")),
        (11, String::new()),
    ];
    assert_rows(capture.screen("at"), &at, "classic @");
    let tab = [
        (6, "❯\u{a0}look at @src\\".to_string()),
        (8, mention(false, "src\\")),
        (9, mention(false, "src\\lib.rs")),
        (10, String::new()),
    ];
    assert_rows(capture.screen("tab"), &tab, "classic tab");
    assert_drawn_cursor(capture.screen("tab"), 6, 15, "classic tab");
    assert_rows(
        capture.screen("tab esc"),
        &[(8, common::shell::DRAFT_FOOTER.into())],
        "classic tab esc",
    );

    // fixtures/discovery/classic-renderer-80x24.json: unselected descriptions are cut.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC);
    let steps = [
        composer(),
        text("open", "/"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (80, 24), &steps);
    let room = 80 - 2 - COLUMN;
    let mut open: Vec<(usize, String)> = classic[..11]
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let shown = cut(described(name), room);
            (8 + index, entry(index == 0, name, &shown, COLUMN))
        })
        .collect();
    open.push((19, format!("    ↓ {} more", classic.len() - 11)));
    assert_rows(capture.screen("open"), &open, "classic 80x24 open");
    probe.assert_no_provider_request();
}

/// Deletes the draft: End, then `count` Backspaces.
fn cleared(label: &str, count: usize) -> Step {
    let mut names = vec!["End"];
    names.extend(std::iter::repeat_n("Backspace", count));
    keys(label, &names)
}

/// `text` cut from the left to `room` cells, starting with '…' when cut.
fn cut_start(text: &str, room: usize) -> String {
    let count = text.chars().count();
    match count <= room {
        true => text.to_owned(),
        false => format!(
            "…{}",
            text.chars().skip(count + 1 - room).collect::<String>()
        ),
    }
}

/// `text` on one row of `room` cells, or wrapped at words onto two, the second cut with '…'.
fn two_rows(text: &str, room: usize) -> Vec<String> {
    if text.chars().count() <= room {
        return vec![text.to_owned()];
    }
    let mut first = String::new();
    let mut words = text.split(' ').peekable();
    while let Some(word) = words.peek() {
        let gap = usize::from(!first.is_empty());
        if first.chars().count() + gap + word.chars().count() > room {
            break;
        }
        if gap == 1 {
            first.push(' ');
        }
        first.push_str(word);
        words.next();
    }
    let rest = words.collect::<Vec<_>>().join(" ");
    vec![first, cut(&rest, room)]
}

/// A menu entry's rows at `column` on a `width`-column screen: the label cut from the left to
/// `column` - 6 cells and the description on the cells from `column` to `width` - 2.
fn wrapped(
    selected: bool,
    label: &str,
    description: &str,
    column: usize,
    width: usize,
) -> Vec<String> {
    let lines = two_rows(description, width - 2 - column);
    let mut rows = vec![entry(
        selected,
        &cut_start(label, column - 6),
        &lines[0],
        column,
    )];
    rows.extend(lines.get(1).map(|line| continued(line, column)));
    rows
}

/// Each entry's rows, the one at `selected` marked.
fn blocks(
    entries: &[(&str, &str)],
    selected: Option<usize>,
    column: usize,
    width: usize,
) -> Vec<Vec<String>> {
    entries
        .iter()
        .enumerate()
        .map(|(index, (label, description))| {
            wrapped(Some(index) == selected, label, description, column, width)
        })
        .collect()
}

/// Built-in names with their descriptions.
fn built_in(names: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    names.iter().map(|name| (*name, described(name))).collect()
}

/// Every built-in name in the unfiltered menu's order.
fn every_built_in() -> Vec<&'static str> {
    BUILT_INS.iter().map(|(name, _)| *name).collect()
}

/// `rows` bottom-aligned in the five-row window ending at screen row `bottom`.
fn place(bottom: usize, rows: &[String]) -> Vec<(usize, String)> {
    let mut placed = blank(bottom - 4..=bottom);
    let first = bottom + 1 - rows.len();
    for (index, text) in rows.iter().enumerate() {
        placed[first + index - (bottom - 4)].1 = text.clone();
    }
    placed
}

/// The five-row window of `blocks` around the entry at `selected` (the first when nothing is
/// selected), ending at screen row `bottom`, as the fixtures' windows hold whole entries: up to
/// two rows of entries above the selected one, then the entries below while they fit, then
/// more above while they fit.
fn window(blocks: &[Vec<String>], selected: Option<usize>, bottom: usize) -> Vec<(usize, String)> {
    let at = selected.unwrap_or(0);
    let heights: Vec<usize> = blocks.iter().map(Vec::len).collect();
    let (mut start, mut end, mut used, mut above) = (at, at + 1, heights[at], 0);
    while start > 0 && used < 5 && above + heights[start - 1] <= 2 {
        start -= 1;
        above += heights[start];
    }
    used += above;
    while end < blocks.len() && used + heights[end] <= 5 {
        used += heights[end];
        end += 1;
    }
    while start > 0 && used + heights[start - 1] <= 5 {
        start -= 1;
        used += heights[start];
    }
    place(bottom, &blocks[start..end].concat())
}

/// The selected row of the five-row window ending at `bottom`, without its marker.
fn selected_in(screen: &Json, bottom: usize) -> String {
    (bottom - 4..=bottom)
        .map(|index| row(screen, index))
        .find_map(|text| text.strip_prefix("  ❯ ").map(str::to_owned))
        .unwrap_or_default()
}

/// Requires one of the five rows ending at `bottom` to read `expected`.
fn assert_listed(screen: &Json, bottom: usize, expected: &str, context: &str) {
    let rows: Vec<String> = (bottom - 4..=bottom)
        .map(|index| row(screen, index))
        .collect();
    assert!(
        rows.iter().any(|text| text == expected.trim_end()),
        "{context}: {expected:?} is not in {rows:#?}"
    );
}

/// Requires none of the five rows ending at `bottom` to hold `needle`.
fn assert_not_listed(screen: &Json, bottom: usize, needle: &str, context: &str) {
    let rows: Vec<String> = (bottom - 4..=bottom)
        .map(|index| row(screen, index))
        .collect();
    assert!(
        !rows.iter().any(|text| text.contains(needle)),
        "{context}: {needle:?} is in {rows:#?}"
    );
}

/// `count` presses of Down, each its own step `{prefix} {n}`.
fn walk(prefix: &str, count: usize) -> Vec<Step> {
    (1..=count)
        .map(|press| keys(&format!("{prefix} {press}"), &["Down"]))
        .collect()
}

/// The selected rows after each step of [`walk`].
fn walked(capture: &Capture, prefix: &str, count: usize, bottom: usize) -> Vec<String> {
    (1..=count)
        .map(|press| selected_in(capture.screen(&format!("{prefix} {press}")), bottom))
        .collect()
}

/// The workspace of fixtures/discovery/mention-keys-*.json and menu-and-mention-list-*.json.
fn keys_workspace(workspace: &Path) {
    let files = [
        ("README.md", "# Probe workspace\n"),
        ("notes.txt", "probe notes\n"),
        ("alpha.txt", "alpha\n"),
        ("alpine/one.txt", "one\n"),
        ("docs/guide.md", "# Guide\n"),
    ];
    for (name, content) in files {
        let path = workspace.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// Ryuzi's '/he' list, including the bundled /debug skill.
const HE: [&str; 8] = [
    "/help",
    "/theme",
    "/rewind",
    "/tasks",
    "/debug",
    "/fork",
    "/subtask",
    "/team-onboarding",
];

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_menu_and_mention_keys_in_the_default_renderer() {
    for size in [(120, 40), (80, 24)] {
        menu_keys(size);
        mention_keys(size);
    }
}

/// fixtures/discovery/menu-keys-{size}.json, launch 2. Enter on /theme opens /theme's picker in
/// the comparator, which is /theme's own entry, so it is left out; the mid-draft '/sim' lists a
/// bundled skill there, which Ryuzi does not ship, so Ryuzi lists nothing and Tab does nothing.
fn menu_keys(size: (usize, usize)) {
    let (width, height) = size;
    let (bottom, draft) = (height - 5, height - 3);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let he = |selected| {
        window(
            &blocks(&built_in(&HE), selected, COLUMN, width),
            selected,
            bottom,
        )
    };
    let with_draft = |mut rows: Vec<(usize, String)>, text: &str| {
        rows.extend(composer_rows(size, text));
        rows
    };
    let closed = |text: &str| with_draft(blank(bottom - 4..=bottom), text);
    let all = built_in(&every_built_in());
    let unfiltered = |selected| window(&blocks(&all, selected, COLUMN, width), selected, bottom);
    let armed = vec![(bottom, ending_at(ESC_HINT, width - 2))];
    // '/h' lists /help, /hooks and /theme first, as the fixture's rows do; /batch is next, and
    // the two rows of /deep-research no longer fit.
    let listed = entries(&["/help", "/hooks", "/theme", "/batch"], Some(0), COLUMN);
    let mut h = blank(bottom - 4..=bottom - 4);
    h.extend(from(bottom - 3, &listed));
    let none = vec![(bottom, "  No commands match \"/hello\"".to_string())];
    let script: Vec<(Step, Option<Checked>)> = vec![
        (composer(), None),
        (text("he", "/he"), Some((with_draft(he(Some(0)), "/he"), 5))),
        (keys("he down", &["Down"]), Some((he(Some(1)), 5))),
        (keys("he tab", &["Tab"]), Some((closed("/theme"), 9))),
        (cleared("tab cleared", 7), None),
        (text("again", "/he"), Some((he(Some(0)), 5))),
        (keys("up", &["Up"]), Some((he(Some(7)), 5))),
        (keys("up down", &["Down"]), Some((he(Some(0)), 5))),
        (keys("up again", &["Up"]), Some((he(Some(7)), 5))),
        (keys("up twice", &["Up"]), Some((he(Some(6)), 5))),
        (cleared("he cleared", 3), None),
        (
            text("slash", "/"),
            Some((with_draft(unfiltered(Some(0)), "/"), 3)),
        ),
        (
            keys("page down", &["PageDown"]),
            Some((unfiltered(Some(0)), 3)),
        ),
        (
            keys("page down again", &["PageDown"]),
            Some((unfiltered(Some(0)), 3)),
        ),
        (keys("page up", &["PageUp"]), Some((unfiltered(Some(0)), 3))),
        (keys("down", &["Down"]), Some((unfiltered(Some(1)), 3))),
        (
            keys("page up again", &["PageUp"]),
            Some((unfiltered(Some(1)), 3)),
        ),
        (keys("esc", &["Esc"]), Some((closed("/"), 3))),
        (
            keys("esc again", &["Esc"]),
            Some((with_draft(armed, "/"), 3)),
        ),
        // The hint's end is what this step reads, so its rows are not waited for.
        (sleep("later", 2500), None),
        (
            text("reopened", "he"),
            Some((with_draft(he(Some(0)), "/he"), 5)),
        ),
        (keys("h", &["Backspace"]), Some((h, 4))),
        (
            keys("lone slash", &["Backspace"]),
            Some((with_draft(unfiltered(Some(0)), "/"), 3)),
        ),
        (keys("emptied", &["Backspace"]), Some((closed(""), 2))),
        (text("hello", "hello"), Some((closed("hello"), 7))),
        (keys("home", &["Home"]), Some((closed("hello"), 2))),
        (text("no match", "/"), Some((with_draft(none, "/hello"), 3))),
        (
            keys("unslashed", &["Backspace"]),
            Some((closed("hello"), 2)),
        ),
        (cleared("hello cleared", 5), None),
        (text("mid slash", "hello /"), Some((closed("hello /"), 9))),
        (text("sim", "sim"), Some((closed("hello /sim"), 12))),
        (keys("sim tab", &["Tab"]), Some((closed("hello /sim"), 12))),
        (keys("exit", &["Ctrl+C", "Ctrl+C"]), None),
        (wait_exit("exited"), None),
    ];
    let capture = probe.launch(&workspace, size, &waiting(&script, height));
    let context = |step: &str| format!("menu keys {width}x{height} {step}");
    let check = |step: &str, rows: &[(usize, String)], column: usize| {
        assert_rows(capture.screen(step), rows, &context(step));
        assert_drawn_cursor(capture.screen(step), draft, column, &context(step));
    };
    for (step, checked) in &script {
        if let Some((rows, column)) = checked {
            check(&step.label(), rows, *column);
        }
    }
    check("later", &closed("/"), 3);
    assert_eq!(capture.exit_code(), 0, "{}", context("exit"));
    assert_profile(&probe, &[], &context("files"));
    probe.assert_no_provider_request();
}

/// The rows a step's check reads and the drawn cursor's column on the draft row.
type Checked = (Vec<(usize, String)>, usize);

/// The steps of `script` on a screen `height` rows tall: each checked step waits for the rows its
/// check reads ([`drawn_rows`]), as a visible prompt alone does not show that the list settled.
fn waiting(script: &[(Step, Option<Checked>)], height: usize) -> Vec<Step> {
    script
        .iter()
        .flat_map(|(step, checked)| match checked {
            Some((rows, _)) => drawn_rows(step.clone(), rows, height).to_vec(),
            None => vec![step.clone()],
        })
        .collect()
}

/// fixtures/discovery/mention-keys-{size}.json, launch 3, without the built-in agent rows (M6)
/// and the submission of a prompt (M2).
fn mention_keys(size: (usize, usize)) {
    let (width, height) = size;
    let (bottom, draft) = (height - 5, height - 3);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    keys_workspace(&workspace);
    let with_draft = |mut rows: Vec<(usize, String)>, text: &str| {
        rows.extend(composer_rows(size, text));
        rows
    };
    let alp = ["alpine\\", "alpha.txt", "alpine\\one.txt"];
    let listed = |selected| list(bottom, &alp, selected);
    let typed = || Some((with_draft(listed(None), "@alp"), 6));
    let closed = |text: &str| with_draft(blank(bottom - 4..=bottom), text);
    let readme = list(bottom, &["README.md"], None);
    let no = list(bottom, &["notes.txt", "alpine\\one.txt"], None);
    let top = ["alpha.txt", "alpine\\", "docs\\", "notes.txt", "README.md"];
    // A folder goes in with one space after it, as the drawn cursor shows.
    let script: Vec<(Step, Option<Checked>)> = vec![
        (composer(), None),
        (text("alp", "@alp"), typed()),
        (keys("alp down", &["Down"]), Some((listed(Some(0)), 6))),
        (keys("alp tab", &["Tab"]), Some((closed("@alpine\\"), 11))),
        (cleared("c1", 9), None),
        (text("alp2", "@alp"), typed()),
        (
            keys("alp2 down", &["Down", "Down"]),
            Some((listed(Some(1)), 6)),
        ),
        (keys("alp2 tab", &["Tab"]), Some((closed("@alpha.txt"), 13))),
        (cleared("c2", 11), None),
        (text("alp3", "@alp"), typed()),
        (keys("alp3 down", &["Down"]), None),
        (
            keys("alp3 enter", &["Enter"]),
            Some((closed("@alpine\\"), 11)),
        ),
        (cleared("c3", 9), None),
        (text("alp4", "@alp"), typed()),
        (keys("alp4 down", &["Down", "Down"]), None),
        (
            keys("alp4 enter", &["Enter"]),
            Some((closed("@alpha.txt"), 13)),
        ),
        (cleared("c4", 11), None),
        (text("alp5", "@alp"), typed()),
        (keys("alp5 tab", &["Tab"]), Some((closed("@alpine\\"), 11))),
        (cleared("c5", 9), None),
        (text("alp6", "@alp"), typed()),
        (keys("alp6 up", &["Up"]), Some((listed(Some(2)), 6))),
        (keys("alp6 up2", &["Up"]), Some((listed(Some(1)), 6))),
        (keys("alp6 down", &["Down"]), Some((listed(Some(2)), 6))),
        (keys("alp6 down2", &["Down"]), Some((listed(Some(0)), 6))),
        (cleared("c6", 4), None),
        (
            text("read", "look at @READ"),
            Some((with_draft(readme.clone(), "look at @READ"), 15)),
        ),
        (keys("left", &["Left"]), Some((readme.clone(), 14))),
        (keys("left2", &["Left"]), Some((readme.clone(), 13))),
        (
            keys("read esc", &["Esc"]),
            Some((closed("look at @READ"), 13)),
        ),
        (text("x", "X"), Some((closed("look at @REXAD"), 14))),
        (cleared("c7", 14), None),
        (
            text("no", "look at @no"),
            Some((with_draft(no, "look at @no"), 13)),
        ),
        // Both queries list notes.txt. Wait for the new draft first, then the unmasked row.
        (
            keys("n draft", &["Backspace"]),
            Some((composer_rows(size, "look at @n"), 12)),
        ),
        (wait_for("n", "\n    + notes.txt\n"), None),
        (
            keys("at", &["Backspace"]),
            Some((with_draft(list(bottom, &top, None), "look at @"), 11)),
        ),
        (
            keys("look at", &["Backspace"]),
            Some((closed("look at"), 10)),
        ),
        (cleared("c8", 8), None),
        (
            text("please", "look at  please"),
            Some((closed("look at  please"), 17)),
        ),
        (
            keys_apart("lefts", &["Left"; 7], 30),
            Some((closed("look at  please"), 10)),
        ),
        (
            text("mid read", "@READ"),
            Some((with_draft(readme.clone(), "look at @READ please"), 15)),
        ),
        (
            keys("mid down", &["Down"]),
            Some((list(bottom, &["README.md"], Some(0)), 15)),
        ),
        (
            keys("mid enter", &["Enter"]),
            Some((closed("look at @README.md  please"), 21)),
        ),
        (cleared("c9", 26), None),
        (
            text("read again", "@READ"),
            Some((with_draft(readme.clone(), "@READ"), 7)),
        ),
        (keys("exit", &["Ctrl+C", "Ctrl+C"]), None),
        (wait_exit("exited"), None),
    ];
    let capture = probe.launch(&workspace, size, &waiting(&script, height));
    let context = |step: &str| format!("mention keys {width}x{height} {step}");
    for (step, checked) in &script {
        if let Some((rows, column)) = checked {
            let step = step.label();
            assert_rows(capture.screen(&step), rows, &context(&step));
            assert_drawn_cursor(capture.screen(&step), draft, *column, &context(&step));
        }
    }
    assert!(
        capture.wait_text("n").contains("    + notes.txt"),
        "the @n wait must include the unmasked mention row"
    );
    assert_drawn_cursor(capture.screen("n"), draft, 12, &context("n"));
    let first = (bottom - 4..=bottom)
        .map(|index| row(capture.screen("n"), index))
        .find(|text| !text.is_empty());
    assert_eq!(first, Some(mention(false, "notes.txt")), "{}", context("n"));
    assert_eq!(capture.exit_code(), 0, "{}", context("exit"));
    assert_profile(&probe, &[], &context("files"));
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn contributed_commands_in_the_default_renderer() {
    // fixtures/discovery/contributed-commands-120x40.json and -80x24.json, launch 2, with the
    // profile's commands/ and skills/ (ADR 0004). The skill shadows /probe-dup.
    for (size, column) in [((120, 40), 38), ((80, 24), 36)] {
        contributed_commands(size, column);
    }
}

fn contributed_commands(size: (usize, usize), column: usize) {
    let (width, height) = size;
    let (bottom, draft) = (height - 5, height - 3);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let files = [
        ("commands/help.md", "---\ndescription: Probe user command named like the built-in help\n---\nSay the word userhelp.\n"),
        ("commands/simplify.md", "---\ndescription: Probe user command named like a bundled skill\n---\nSay the word usersimplify.\n"),
        ("commands/probe-dup.md", "---\ndescription: Probe user command that shares its name with a user skill\n---\nSay the word dupcommand.\n"),
        ("skills/probe-dup/SKILL.md", "---\nname: probe-dup\ndescription: Probe user skill that shares its name with a user command\n---\nSay the word dupskill.\n"),
        ("commands/bad-front.md", "---\ndescription: [unclosed\nargument-hint: <x>\n---\nBody line of the probe command with invalid front matter.\n"),
        ("commands/bad-quote.md", "---\ndescription: \"unterminated quote\nargument-hint: <y>\n---\nBody line of the probe command whose front matter does not parse.\n"),
        ("commands/team/deploy-x.md", "---\ndescription: Probe command in a profile subfolder\nargument-hint: \"[target]\"\n---\nSay team deploy.\n"),
        ("commands/team/nested/leaf.md", "---\ndescription: Probe command two subfolders down\n---\nSay leaf.\n"),
        ("commands/probe-command-with-a-long-name.md", "---\ndescription: User command with a 30-character name\n---\nSay hello.\n"),
        ("commands/long-desc.md", "---\ndescription: Probe user command whose description is long enough to wrap at eighty columns and then some more words\n---\nSay long.\n"),
    ];
    for (name, content) in files {
        let path = probe.profile.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let steps = [
        composer(),
        text("open", "/"),
        keys("esc", &["Esc"]),
        cleared("c0", 1),
        text("hel", "/hel"),
        cleared("c1", 4),
        text("simp", "/simp"),
        cleared("c2", 5),
        text("probe", "/probe-d"),
        keys("probe tab", &["Tab"]),
        cleared("c3", 11),
        text("bad", "/bad"),
        keys("bad tab", &["Tab"]),
        cleared("c4", 11),
        text("team", "/team"),
        keys("move down", &["Down"]),
        wait_for("team down", "❯ /team-onboarding"),
        keys("team tab", &["Tab"]),
        cleared("c5", 17),
        text("leaf", "/leaf"),
        cleared("c6", 5),
        text("long", "/long"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, size, &steps);
    let context = |step: &str| format!("contributed commands {width}x{height} {step}");
    let check = |step: &str, entries: &[(&str, &str)], selected: Option<usize>, text: &str| {
        let mut rows = window(&blocks(entries, selected, column, width), selected, bottom);
        rows.extend(composer_rows(size, text));
        assert_rows(capture.screen(step), &rows, &context(step));
        let cursor = 2 + text.chars().count();
        assert_drawn_cursor(capture.screen(step), draft, cursor, &context(step));
    };
    let typed = |step: &str, text: &str, cursor: usize| {
        let mut rows = blank(bottom - 4..=bottom);
        rows.extend(composer_rows(size, text));
        assert_rows(capture.screen(step), &rows, &context(step));
        assert_drawn_cursor(capture.screen(step), draft, cursor, &context(step));
    };
    check("open", &built_in(&every_built_in()), Some(0), "/");
    typed("esc", "/", 3);
    let user_help = (
        "/help",
        "Probe user command named like the built-in help (user)",
    );
    let help = [
        user_help,
        ("/help", described("/help")),
        ("/debug", described("/debug")),
        ("/team-onboarding", described("/team-onboarding")),
    ];
    check("hel", &help, Some(0), "/hel");
    let simplify = (
        "/simplify",
        "Probe user command named like a bundled skill (user)",
    );
    check("simp", &[simplify], Some(0), "/simp");
    let long_name = (
        "/probe-command-with-a-long-name",
        "User command with a 30-character name (user)",
    );
    let dup = (
        "/probe-dup",
        "Probe user skill that shares its name with a user command (user)",
    );
    check("probe", &[dup, long_name], Some(0), "/probe-d");
    typed("probe tab", "/probe-dup", 13);
    let bad = [
        ("/bad-front", "[unclosed (user)"),
        (
            "/bad-quote",
            "Body line of the probe command whose front matter does not parse. (user)",
        ),
    ];
    check("bad", &bad, Some(0), "/bad");
    typed("bad tab", "/bad-front  <x>", 13);
    let team = [
        (
            "/team:deploy-x",
            "Probe command in a profile subfolder (user)",
        ),
        ("/team-onboarding", described("/team-onboarding")),
        (
            "/team:nested:leaf",
            "Probe command two subfolders down (user)",
        ),
        ("/terminal-setup", described("/terminal-setup")),
    ];
    check("team", &team, Some(0), "/team");
    let mut down = window(&blocks(&team, Some(1), column, width), Some(1), bottom);
    down.extend(composer_rows(size, "/team"));
    assert_rows(capture.screen("team down"), &down, &context("team down"));
    typed("team tab", "/team-onboarding", 19);
    let leaf = [
        (
            "/team:nested:leaf",
            "Probe command two subfolders down (user)",
        ),
        ("/release-notes", described("/release-notes")),
        ("/clear", described("/clear")),
    ];
    check("leaf", &leaf, Some(0), "/leaf");
    let long = [
        (
            "/long-desc",
            "Probe user command whose description is long enough to wrap at eighty columns and then some more words (user)",
        ),
        long_name,
        ("/login", described("/login")),
        ("/logout", described("/logout")),
    ];
    check("long", &long, Some(0), "/long");
    assert_eq!(capture.exit_code(), 0, "{}", context("exit"));
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_menu_and_mention_list_at_narrow_sizes() {
    // fixtures/discovery/menu-and-mention-list-70x24.json, -60x20.json and -40x20.json, at
    // Ryuzi's own column: 23 at 70 and 60 columns, held at floor(2 * 40 / 5) + 4 = 20 at 40.
    for (size, column) in [((70, 24), COLUMN), ((60, 20), COLUMN), ((40, 20), 20)] {
        narrow(size, column);
    }
}

fn narrow(size: (usize, usize), column: usize) {
    let (width, height) = size;
    let (bottom, draft) = (height - 5, height - 3);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    keys_workspace(&workspace);
    let with_draft = |mut rows: Vec<(usize, String)>, text: &str, cursor: usize| {
        rows.extend(composer_rows(size, text));
        Some((rows, cursor))
    };
    let all = built_in(&every_built_in());
    let last = all.len() - 1;
    let unfiltered = |selected| window(&blocks(&all, selected, column, width), selected, bottom);
    let he = window(
        &blocks(&built_in(&HE), Some(0), column, width),
        Some(0),
        bottom,
    );
    let closed = || blank(bottom - 4..=bottom);
    let top = ["alpha.txt", "alpine\\", "docs\\", "notes.txt", "README.md"];
    let alp = ["alpine\\", "alpha.txt", "alpine\\one.txt"];
    let script: Vec<(Step, Option<Checked>)> = vec![
        (composer(), None),
        (text("open", "/"), with_draft(unfiltered(Some(0)), "/", 3)),
        (
            keys("up", &["Up"]),
            with_draft(unfiltered(Some(last)), "/", 3),
        ),
        (
            keys("down", &["Down"]),
            with_draft(unfiltered(Some(0)), "/", 3),
        ),
        (keys("esc", &["Esc"]), with_draft(closed(), "/", 3)),
        (cleared("c1", 1), None),
        (text("he", "/he"), with_draft(he, "/he", 5)),
        (
            keys("tab", &["Tab"]),
            with_draft(closed(), "/help  [command]", 8),
        ),
        (cleared("c2", 6), None),
        (
            text("at", "@"),
            with_draft(list(bottom, &top, None), "@", 3),
        ),
        (
            keys("at walk", &["Down"; 6]),
            with_draft(list(bottom, &top, Some(0)), "@", 3),
        ),
        (keys("at esc", &["Esc"]), with_draft(closed(), "@", 3)),
        (cleared("c3", 1), None),
        (
            text("alp", "@alp"),
            with_draft(list(bottom, &alp, None), "@alp", 6),
        ),
        (
            keys("alp walk", &["Down"; 5]),
            with_draft(list(bottom, &alp, Some(1)), "@alp", 6),
        ),
        (
            keys("alp tab", &["Tab"]),
            with_draft(closed(), "@alpha.txt", 13),
        ),
        (keys("exit", &["Ctrl+C", "Ctrl+C"]), None),
        (wait_exit("exited"), None),
    ];
    let capture = probe.launch(&workspace, size, &waiting(&script, height));
    let context = |step: &str| format!("narrow {width}x{height} {step}");
    for (step, checked) in &script {
        if let Some((rows, cursor)) = checked {
            let step = step.label();
            assert_rows(capture.screen(&step), rows, &context(&step));
            assert_drawn_cursor(capture.screen(&step), draft, *cursor, &context(&step));
        }
    }
    assert_eq!(capture.exit_code(), 0, "{}", context("exit"));
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_mention_list_in_git_at_80x24() {
    // fixtures/discovery/mention-list-git-commits-80x24.json, without the built-in agent rows
    // (M6), git on PATH behind the egress guard.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    mention_workspace(&workspace);
    init_repository(&probe, &workspace);
    commit_all(&probe, &workspace, "Add probe workspace");
    fs::write(workspace.join("docs/guide.md"), "# Guide\n\nMore.\n").unwrap();
    commit_all(&probe, &workspace, "Extend the guide");
    let every = [
        ".git\\",
        ".gitignore",
        "docs\\",
        "notes.txt",
        "README.md",
        "secret.log",
        "src\\",
        ".git\\",
    ];
    let mut steps = vec![
        composer(),
        text("at query", "@"),
        wait_for("at", "+ .git\\"),
    ];
    for (i, path) in every.iter().enumerate() {
        let label = format!("at {}", i + 1);
        steps.push(keys(&format!("down {label}"), &["Down"]));
        steps.push(wait_for(&label, &mention(true, path)));
    }
    steps.extend([
        keys("at esc", &["Esc"]),
        cleared("c1", 1),
        text("sec", "@sec"),
        cleared("c2", 4),
        text("app", "@app"),
        keys("app down", &["Down"; 3]),
        keys("app tab", &["Tab"]),
        cleared("c3", 8),
        text("src", "@src"),
        keys("src down", &["Down"]),
        keys("src tab", &["Tab"]),
        keys("src esc", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ]);
    let capture = probe.launch_with(&[], &workspace, (80, 24), &steps, &with_git(&probe));
    assert_no_ssh(&probe);
    let top = [".git\\", ".gitignore", "docs\\", "notes.txt", "README.md"];
    let mut at = list(19, &top, None);
    at.extend(composer_rows((80, 24), "@"));
    assert_rows(capture.screen("at"), &at, "git 80x24 @");
    assert_drawn_cursor(capture.screen("at"), 21, 3, "git 80x24 @");
    let every: Vec<String> = every.iter().map(|path| format!("+ {path}")).collect();
    assert_eq!(walked(&capture, "at", 8, 19), every, "git 80x24 walk");
    let mut closed = blank(15..=19);
    closed.extend(composer_rows((80, 24), "@"));
    assert_rows(capture.screen("at esc"), &closed, "git 80x24 esc");
    let mut sec = blank(15..=19);
    sec.extend(composer_rows((80, 24), "@sec"));
    assert_rows(capture.screen("sec"), &sec, "git 80x24 @sec");
    let app = ["src/app\\", "src/app/main.rs", "src/app/util.rs"];
    let mut listed = list(19, &app, None);
    listed.extend(composer_rows((80, 24), "@app"));
    assert_rows(capture.screen("app"), &listed, "git 80x24 @app");
    let mut tab = list(19, &app, Some(2));
    tab.extend(composer_rows((80, 24), "@src/app"));
    assert_rows(capture.screen("app tab"), &tab, "git 80x24 @app tab");
    assert_drawn_cursor(capture.screen("app tab"), 21, 10, "git 80x24 @app tab");
    let src = [
        "src\\",
        "src/app\\",
        "src/lib.rs",
        "src/app/main.rs",
        "src/app/util.rs",
    ];
    assert_rows(
        capture.screen("src"),
        &list(19, &src, None),
        "git 80x24 @src",
    );
    assert_rows(
        capture.screen("src down"),
        &list(19, &src, Some(0)),
        "git 80x24 down",
    );
    let mut inserted = blank(15..=19);
    inserted.extend(composer_rows((80, 24), "@src\\"));
    assert_rows(capture.screen("src tab"), &inserted, "git 80x24 @src tab");
    assert_drawn_cursor(capture.screen("src tab"), 21, 8, "git 80x24 @src tab");
    assert_rows(
        capture.screen("src esc"),
        &composer_rows((80, 24), "@src\\"),
        "git 80x24 @src esc",
    );
    assert_drawn_cursor(capture.screen("src esc"), 21, 8, "git 80x24 @src esc");
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}

/// The agents of fixtures/discovery/agent-mentions-120x40.json, under Ryuzi's folders: the
/// profile's agents/ (ADR 0004) and the Workspace's .ryuzi/agents/ (ADR 0005). Returns the
/// agent files, which the @ index holds by their absolute paths.
fn agent_files(profile: &Path, workspace: &Path) -> Vec<PathBuf> {
    let agent = |name: &str, description: Option<&str>| {
        let described = description.map_or(String::new(), |text| format!("description: {text}\n"));
        format!("---\nname: {name}\n{described}---\nYou are {name}. Reply briefly.\n")
    };
    let user = profile.join("agents");
    let project = workspace.join(".ryuzi").join("agents");
    let agents = [
        (user.join("probe-user-agent.md"), agent("probe-user-agent", Some("Probe user agent for mention checks"))),
        (user.join("shared-agent.md"), agent("shared-agent", Some("Shared agent (user copy)"))),
        (
            user.join("agent-with-a-much-longer-probe-name.md"),
            agent("agent-with-a-much-longer-probe-name", Some("Probe agent whose description is long enough to be cut at the end of the mention row")),
        ),
        (user.join("no-description-agent.md"), agent("no-description-agent", None)),
        (project.join("probe-project-agent.md"), agent("probe-project-agent", Some("Probe project agent for mention checks"))),
        (project.join("shared-agent.md"), agent("shared-agent", Some("Shared agent (project copy)"))),
    ];
    let others = [
        (
            workspace.join("README.md"),
            "# Agent mention workspace\n".to_string(),
        ),
        (
            workspace.join("notes.txt"),
            "agent probe notes\n".to_string(),
        ),
        (
            workspace.join("src").join("lib.rs"),
            "pub fn probe() {}\n".to_string(),
        ),
    ];
    for (path, content) in agents.iter().chain(&others) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    agents.into_iter().map(|(path, _)| path).collect()
}

/// An @ list row of an agent at `width` columns, among agents whose longest label is
/// `longest` cells: '* ', the label 'name (agent)', spaces to cell 6 + the label column + 3,
/// where the label column is the longest label held to 40% of the width but never less than
/// this label, then the description cut to 60 cells and to end before cell `width` - 2.
fn agent_row(
    selected: bool,
    name: &str,
    description: &str,
    longest: usize,
    width: usize,
) -> String {
    let marker = if selected { "  ❯ " } else { "    " };
    let label = format!("{name} (agent)");
    let held = label.chars().count().max(longest.min(width * 2 / 5));
    let gap = " ".repeat(held - label.chars().count() + 3);
    let shown = cut(&cut(description, 60), width - 8 - held - 3);
    format!("{marker}* {label}{gap}{shown}")
}

/// `path` as a file row of `width - 8` cells holds it: cut in its head so that its last
/// segment stays whole after '…', or to its last cells after '…' when that segment is too
/// long.
fn shortened(path: &str, width: usize) -> String {
    let room = width - 8;
    let count = path.chars().count();
    if count <= room {
        return path.to_owned();
    }
    let split = path.rfind('/').or_else(|| path.rfind('\\')).unwrap_or(0);
    let tail = &path[split..];
    let tail_count = tail.chars().count();
    if tail_count >= room - 1 {
        return cut_start(path, room);
    }
    let head: String = path.chars().take(room - 1 - tail_count).collect();
    format!("{head}…{tail}")
}

/// A file row of an absolute path at `width` columns.
fn far(selected: bool, path: &Path, folder: bool, width: usize) -> String {
    let mut text = path.to_string_lossy().into_owned();
    if folder {
        text.push('\\');
    }
    mention(selected, &shortened(&text, width))
}

/// A folder as the @ index holds it, with a trailing separator.
fn folder_text(folder: &Path) -> String {
    format!("{}\\", folder.to_string_lossy())
}

/// The absolute paths the @ index holds for the `config` files Ryuzi reads its commands and
/// agents from: each file, and each folder above it up to the drive root.
fn indexed(config: &[PathBuf]) -> Vec<String> {
    let mut paths = Vec::new();
    for file in config {
        let folders = file
            .ancestors()
            .skip(1)
            .filter(|folder| folder.parent().is_some())
            .map(folder_text);
        for path in std::iter::once(file.to_string_lossy().into_owned()).chain(folders) {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

/// The paths of [`indexed`] that hold the letters of `query` in order, sorted: ignoring case
/// unless the query has a capital letter, as the @ index matches.
fn matching(config: &[PathBuf], query: &str) -> Vec<String> {
    let exact = query.chars().any(char::is_uppercase);
    let mut found: Vec<String> = indexed(config)
        .into_iter()
        .filter(|path| {
            let mut letters = query.chars().peekable();
            let path = if exact {
                path.clone()
            } else {
                path.to_lowercase()
            };
            for c in path.chars() {
                if letters.peek() == Some(&c) {
                    letters.next();
                }
            }
            letters.peek().is_none()
        })
        .collect();
    found.sort();
    found
}

/// Fails unless the absolute paths of the @ index that match `query` are `expected`. A match
/// may take its letters from the probe root and from the folders and files below it together,
/// so a root whose path supplies some of them adds rows to the fixture's form, and moves the
/// others: the run then cannot reproduce that form.
fn assert_form(config: &[PathBuf], query: &str, expected: &[String], form: &str) {
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(
        matching(config, query),
        expected,
        "{form}: the absolute paths of the @ index that hold the letters of '{query}' in order \
         are not the form's; with the probe root's letters, other paths match: set \
         RYUZI_TEST_ROOT to a folder whose path does not supply them"
    );
}

#[test]
fn the_form_guard_sees_letters_split_between_the_root_and_the_files() {
    // The standards review of wave 8: 's' from the root's 'qs', 'h' and 'a' from 'root-head',
    // 'r' and 'e' from 'profile' and 'd' from 'no-description' make the agent file without a
    // description match '@shared', and so every other agent file. Under 'r2' only the three
    // of form A match. The roots are made up: no test names a machine's folder.
    let config = |root: &str| {
        let profile = Path::new(root).join("profile").join("agents");
        let project = Path::new(root).join("ws").join(".ryuzi").join("agents");
        let mut files: Vec<PathBuf> = [
            "probe-user-agent.md",
            "shared-agent.md",
            "agent-with-a-much-longer-probe-name.md",
            "no-description-agent.md",
        ]
        .iter()
        .map(|name| profile.join(name))
        .collect();
        files.extend(["probe-project-agent.md", "shared-agent.md"].map(|name| project.join(name)));
        files
    };
    let shared = |root: &str| -> Vec<String> {
        [
            r"profile\agents\shared-agent.md",
            r"ws\.ryuzi\agents\shared-agent.md",
            r"profile\agents\agent-with-a-much-longer-probe-name.md",
        ]
        .iter()
        .map(|path| format!(r"{root}\{path}"))
        .collect()
    };
    let good = r"Q:\qs\r2\p1-0-1";
    let mut expected = shared(good);
    expected.sort();
    assert_eq!(matching(&config(good), "shared"), expected);
    let bad = r"Q:\qs\root-head\p1-0-1";
    let mut expected: Vec<String> = config(bad)
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    expected.sort();
    assert_eq!(matching(&config(bad), "shared"), expected);
    // Every folder above a file is indexed, up to the drive root.
    let held = indexed(&config(good));
    assert!(held.contains(&r"Q:\qs\".to_string()));
    assert!(!held.contains(&r"Q:\".to_string()));
}

#[test]
fn the_git_guard_sees_a_root_that_supplies_a_querys_letters() {
    // The parity check of be4a5c8 (evidence ce804774-6b60-4c80-8277-94b3ffea864b) ran the git
    // lane under a root whose 'a', with the 'p' of the probe's own folder and of 'repo', spelled
    // '@app' in the indexed path of the root's command file, so the subfolder's list gained rows.
    // A root without them adds none. A query with a capital letter matches only in its own case.
    // The roots are made up: no test names a machine's folder.
    let config = |root: &str| {
        let run = Path::new(root).join("run").join("repo");
        [
            run.join(r".ryuzi\commands\root-cmd.md"),
            run.join(r"sub\.ryuzi\commands\sub-cmd.md"),
        ]
    };
    let bad = r"Q:\a\t\p1-0-1";
    assert!(matching(&config(bad), "app")
        .contains(&format!(r"{bad}\run\repo\.ryuzi\commands\root-cmd.md")));
    let good = r"Q:\q\t\p1-0-1";
    for query in ["READ", "leaf", "app", "notes"] {
        assert!(matching(&config(good), query).is_empty(), "{query}");
    }
    let lower = r"Q:\read\t\p1-0-1";
    assert!(matching(&config(lower), "READ").is_empty());
    assert!(!matching(&config(lower), "read").is_empty());
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn agent_rows_in_the_mention_list() {
    // fixtures/discovery/agent-mentions-120x40.json, launches 2 and 3, form A: no folder above
    // the loaded agent files holds a query's letters, alone or with the folders and files below
    // it. Built-in agent rows wait for M6.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let config = agent_files(&probe.profile, &workspace);
    let profile_agents = probe.profile.join("agents");
    let workspace_agents = workspace.join(".ryuzi").join("agents");
    let file = |folder: &Path, name: &str| folder.join(name).to_string_lossy().into_owned();
    let shared_files = [
        file(&profile_agents, "shared-agent.md"),
        file(&workspace_agents, "shared-agent.md"),
        file(&profile_agents, "agent-with-a-much-longer-probe-name.md"),
    ];
    assert_form(&config, "shared", &shared_files, "form A");
    let no_desc = [file(&profile_agents, "no-description-agent.md")];
    assert_form(&config, "no-desc", &no_desc, "form A");
    let mut agent_paths: Vec<String> = config
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    agent_paths.extend([folder_text(&profile_agents), folder_text(&workspace_agents)]);
    assert_form(&config, "agent", &agent_paths, "form A");
    let mut steps = vec![composer(), text("at", "@")];
    steps.extend(walk("at", 9));
    steps.extend([
        keys("at esc", &["Esc"]),
        cleared("c1", 1),
        text("shared", "@shared"),
    ]);
    steps.extend(walk("shared", 6));
    steps.extend([
        keys("shared esc", &["Esc"]),
        cleared("c2", 7),
        text("agent", "@agent"),
    ]);
    steps.extend(walk("agent", 3));
    steps.extend([
        keys("agent enter", &["Enter"]),
        cleared("c3", 24),
        text("no-desc", "@no-desc"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ]);
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let longest = "agent-with-a-much-longer-probe-name (agent)"
        .chars()
        .count();
    let long = |selected| {
        agent_row(
            selected,
            "agent-with-a-much-longer-probe-name",
            "Probe agent whose description is long enough to be cut at the end of the mention row",
            longest,
            120,
        )
    };
    let project = |selected| {
        agent_row(
            selected,
            "probe-project-agent",
            "Probe project agent for mention checks",
            longest,
            120,
        )
    };
    let user = |selected| {
        agent_row(
            selected,
            "probe-user-agent",
            "Probe user agent for mention checks",
            longest,
            120,
        )
    };
    let shared = |selected, longest| {
        agent_row(
            selected,
            "shared-agent",
            "Shared agent (project copy)",
            longest,
            120,
        )
    };
    let mut at = vec![
        mention(false, ".ryuzi\\"),
        mention(false, "notes.txt"),
        mention(false, "README.md"),
        mention(false, "src\\"),
        long(false),
    ];
    let mut rows = place(35, &at);
    rows.extend(composer_rows((120, 40), "@"));
    assert_rows(capture.screen("at"), &rows, "bare @");
    assert_drawn_cursor(capture.screen("at"), 37, 3, "bare @");
    // The launch folder's entries, then the agents in the order of their names.
    let first = at[0].clone();
    at.extend([project(false), user(false), shared(false, longest), first]);
    let unmarked: Vec<String> = at.iter().map(|text| text[4..].to_owned()).collect();
    assert_eq!(walked(&capture, "at", 9, 35), unmarked, "bare @ walk");
    // '@shared': the relative path, the project's agent (it hides the user's), then the
    // absolute paths of the agent files that hold the letters.
    let shared_label = "shared-agent (agent)".chars().count();
    let rows = [
        mention(false, ".ryuzi\\agents\\shared-agent.md"),
        shared(false, shared_label),
        far(false, &profile_agents.join("shared-agent.md"), false, 120),
        far(false, &workspace_agents.join("shared-agent.md"), false, 120),
        far(
            false,
            &profile_agents.join("agent-with-a-much-longer-probe-name.md"),
            false,
            120,
        ),
    ];
    let mut expected = place(35, &rows);
    expected.extend(composer_rows((120, 40), "@shared"));
    assert_rows(capture.screen("shared"), &expected, "@shared");
    let shared_walk: Vec<String> = rows
        .iter()
        .chain(&rows[..1])
        .map(|text| text[4..].to_owned())
        .collect();
    assert_eq!(
        walked(&capture, "shared", 6, 35),
        shared_walk,
        "@shared walk"
    );
    let rows = [
        mention(false, ".ryuzi\\agents\\"),
        long(false),
        shared(false, longest),
        user(false),
        project(false),
    ];
    let mut expected = place(35, &rows);
    expected.extend(composer_rows((120, 40), "@agent"));
    assert_rows(capture.screen("agent"), &expected, "@agent");
    let agent_walk: Vec<String> = rows[..3].iter().map(|text| text[4..].to_owned()).collect();
    assert_eq!(walked(&capture, "agent", 3, 35), agent_walk, "@agent walk");
    let mut entered = blank(31..=35);
    entered.extend(composer_rows((120, 40), "@\"shared-agent (agent)\""));
    assert_rows(capture.screen("agent enter"), &entered, "enter on an agent");
    assert_drawn_cursor(capture.screen("agent enter"), 37, 26, "enter on an agent");
    // An agent without a description is not loaded; its file is still indexed.
    let mut expected = place(
        35,
        &[far(
            false,
            &profile_agents.join("no-description-agent.md"),
            false,
            120,
        )],
    );
    expected.extend(composer_rows((120, 40), "@no-desc"));
    assert_rows(capture.screen("no-desc"), &expected, "@no-desc");
    assert_eq!(capture.exit_code(), 0);
    assert_profile(
        &probe,
        &[
            "agents",
            "agents/agent-with-a-much-longer-probe-name.md",
            "agents/no-description-agent.md",
            "agents/probe-user-agent.md",
            "agents/shared-agent.md",
        ],
        "agent rows",
    );
    probe.assert_no_provider_request();

    // Form B: the run directory's own name holds every query's letters, so it and each folder
    // below it that holds a loaded agent file match too, and no folder above it does.
    let probe = Probe::new();
    let run = probe.dir("shared-agent-no-desc-1");
    let workspace = probe.dir(r"shared-agent-no-desc-1\ws");
    let profile = probe.dir(r"shared-agent-no-desc-1\profile");
    probe.seed_profile(&[&workspace]);
    fs::copy(probe.global_state_path(), profile.join(".ryuzi.json")).unwrap();
    let config = agent_files(&profile, &workspace);
    let mut below: Vec<String> = config
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    below.extend(
        [
            run.clone(),
            workspace.clone(),
            profile.clone(),
            workspace.join(".ryuzi"),
            profile.join("agents"),
            workspace.join(".ryuzi").join("agents"),
        ]
        .iter()
        .map(|folder| folder_text(folder)),
    );
    assert_form(&config, "no-desc", &below, "form B");
    let mut steps = vec![composer(), text("no-desc", "@no-desc")];
    steps.extend(walk("no-desc", 12));
    steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
    let profile_env = [("RYUZI_CONFIG_DIR", profile.to_string_lossy().into_owned())];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &profile_env);
    let agents = profile.join("agents");
    let project_agents = workspace.join(".ryuzi").join("agents");
    let mut expected = [
        far(false, &agents.join("no-description-agent.md"), false, 120),
        far(false, &run, true, 120),
        far(false, &workspace, true, 120),
        far(false, &profile, true, 120),
        far(false, &workspace.join(".ryuzi"), true, 120),
        far(false, &agents, true, 120),
        far(false, &project_agents, true, 120),
        far(false, &agents.join("shared-agent.md"), false, 120),
        far(false, &agents.join("probe-user-agent.md"), false, 120),
        far(false, &project_agents.join("shared-agent.md"), false, 120),
        far(
            false,
            &project_agents.join("probe-project-agent.md"),
            false,
            120,
        ),
        far(
            false,
            &agents.join("agent-with-a-much-longer-probe-name.md"),
            false,
            120,
        ),
    ]
    .iter()
    .map(|text| text[4..].to_owned())
    .collect::<Vec<_>>();
    let mut seen = walked(&capture, "no-desc", 12, 35);
    assert_eq!(seen[0], expected[0], "form B: the agent file first");
    seen.sort();
    expected.sort();
    assert_eq!(
        seen, expected,
        "form B: the run directory and the folders below it"
    );
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_agent_mention_label_in_the_draft() {
    // fixtures/discovery/agent-and-resource-mentions-120x40.json, launch 2, without the MCP
    // resource rows (the MCP client's ticket) and the submission, whose agent note waits for
    // agents (M6): the relative path and the agent lead the list in every run-directory form.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let agent = workspace.join(".ryuzi/agents/probe-agent.md");
    fs::create_dir_all(agent.parent().unwrap()).unwrap();
    fs::write(
        &agent,
        "---\nname: probe-agent\ndescription: Probe agent for mention tests\n---\nYou are the probe agent. Reply briefly.\n",
    )
    .unwrap();
    let mut steps = vec![composer(), text("probe", "@probe-ag")];
    steps.extend(walk("probe", 2));
    steps.extend([
        keys("probe esc", &["Esc"]),
        cleared("c1", 9),
        text("label", "@\"probe-agent (agent)\" say hello"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ]);
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let label = "probe-agent (agent)".chars().count();
    let lead = vec![
        "+ .ryuzi\\agents\\probe-agent.md".to_string(),
        agent_row(
            false,
            "probe-agent",
            "Probe agent for mention tests",
            label,
            120,
        )[4..]
            .to_owned(),
    ];
    assert_eq!(walked(&capture, "probe", 2, 35), lead, "@probe-ag");
    let mut typed = blank(31..=35);
    typed.extend(composer_rows(
        (120, 40),
        "@\"probe-agent (agent)\" say hello",
    ));
    assert_rows(capture.screen("label"), &typed, "the label typed");
    assert_drawn_cursor(capture.screen("label"), 37, 34, "the label typed");
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn hidden_hosted_and_color_commands() {
    // ADR 0038: hidden built-ins listed only for their exact name (evidence 72a1d676, case
    // hidden120), hosted-service commands not available in Ryuzi (ADR 0022), and /color's nine
    // choices (fixtures/discovery/argument-commands.json, launches 1 and 2).
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let hidden = [
        ("/agents", "(removed) Ask Ryuzi to create/manage subagents, or edit .ryuzi/agents/"),
        ("/heapdump", "Dump the JS heap to the Desktop; on Linux with no Desktop folder, the home directory"),
        ("/pro-trial-expired", "Options shown when the hosted plan trial has ended"),
        ("/workflow-launch-exec", "Execute a server-launched workflow handoff (workflow_launch event sessions only)"),
        ("/__remote-workflow", "Run the workflow script delivered in this session environment (server-launched sessions only)"),
        ("/sandbox", "◯ sandbox disabled (⏎ to configure)"),
    ];
    let mut steps = vec![composer()];
    for (name, _) in hidden {
        steps.push(text(name, name));
        steps.push(cleared(&format!("{name} cleared"), name.len()));
    }
    steps.extend([
        text("/agent", "/agent"),
        cleared("/agent cleared", 6),
        text("/AGENTS", "/AGENTS"),
        cleared("/AGENTS cleared", 7),
        text("open", "/"),
        keys("open esc", &["Esc"]),
        cleared("open cleared", 1),
        text("log", "/log"),
        cleared("log cleared", 4),
        text("upgrade", "/upgrade"),
        keys("upgrade enter", &["Enter"]),
        text("extra", "/extra-usage"),
        keys("extra enter", &["Enter"]),
        text("feedback", "/feedback"),
        keys("feedback enter", &["Enter"]),
        text("mobile", "/mobile now"),
        keys("mobile enter", &["Enter"]),
        text("radio", "/radio"),
        keys("submit radio", &["Enter"]),
        wait_for("radio enter", "/radio is not available in Ryuzi."),
        text("col", "/col"),
        keys("color tab", &["Tab"]),
        keys("color down", &["Down"]),
    ]);
    steps.push(keys("color wrap", &["Down"; 9]));
    steps.extend([
        keys("color up", &["Up"]),
        keys("color chosen", &["Tab"]),
        cleared("color cleared", 14),
        text("mauve", "/color mauve"),
        keys("submit mauve", &["Enter"]),
        wait_for("mauve enter", "isn't an available color"),
        // Two spaces after the name (evidence ce804774-6b60-4c80-8277-94b3ffea864b, spaces120).
        text("color spaced", "/color  mauve"),
        keys("color spaced enter", &["Enter"]),
        text("hlp spaced", "/hlp  me  now"),
        keys("hlp spaced enter", &["Enter"]),
        text("upgrade spaced", "/upgrade  now"),
        keys("upgrade spaced enter", &["Enter"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ]);
    let capture = probe.launch(&workspace, (120, 40), &steps);
    for (name, description) in hidden {
        let shown = wrapped(true, name, description, COLUMN, 120);
        assert_listed(capture.screen(name), 35, &shown[0], name);
    }
    assert_not_listed(
        capture.screen("/agent"),
        35,
        "/agents ",
        "'/agent' does not list /agents",
    );
    let agents = wrapped(true, hidden[0].0, hidden[0].1, COLUMN, 120);
    assert_listed(capture.screen("/AGENTS"), 35, &agents[0], "/AGENTS");
    // The unfiltered menu holds no hidden command, and they leave the column at 23.
    let all = built_in(&every_built_in());
    let mut open = window(&blocks(&all, Some(0), COLUMN, 120), Some(0), 35);
    open.extend(composer_rows((120, 40), "/"));
    assert_rows(capture.screen("open"), &open, "unfiltered");
    let log = [
        entry(true, "/login", "Switch Provider accounts", COLUMN),
        entry(
            false,
            "/logout",
            "Sign out from your Provider account",
            COLUMN,
        ),
    ];
    for text in &log {
        assert_listed(capture.screen("log"), 35, text, "/log");
    }
    let none = [
        (35, "  No commands match \"/upgrade\"".to_string()),
        (37, "❯\u{a0}/upgrade".into()),
    ];
    assert_rows(capture.screen("upgrade"), &none, "/upgrade is never listed");
    let notices = [
        (6, "∷ /upgrade is not available in Ryuzi."),
        (8, "∷ Unknown command: /extra-usage"),
        (10, "∷ /feedback is not available in Ryuzi."),
        (12, "∷ /mobile is not available in Ryuzi."),
        (14, "∷ /radio is not available in Ryuzi."),
    ];
    let steps = [
        "upgrade enter",
        "extra enter",
        "feedback enter",
        "mobile enter",
        "radio enter",
    ];
    for (count, step) in steps.iter().enumerate() {
        let mut rows: Vec<(usize, String)> = notices[..=count]
            .iter()
            .map(|(row, text)| (*row, text.to_string()))
            .collect();
        rows.push((37, "❯\u{a0}".into()));
        assert_rows(capture.screen(step), &rows, step);
    }
    let feedback = entry(
        true,
        "/feedback",
        "Send feedback to the hosted service or report a bug",
        COLUMN,
    );
    assert_listed(capture.screen("feedback"), 35, &feedback, "/feedback");
    let radio = entry(true, "/radio", "Listen to the hosted lo-fi radio", COLUMN);
    assert_listed(capture.screen("radio"), 35, &radio, "/radio");
    let choices = [
        "red", "blue", "green", "yellow", "purple", "orange", "pink", "cyan", "default",
    ];
    let choice =
        |name: &str, selected: bool| format!("{}{name}", if selected { "  ❯ " } else { "    " });
    let shown = |range: std::ops::Range<usize>, selected: Option<usize>| -> Vec<(usize, String)> {
        (31..)
            .zip(range)
            .map(|(row, index)| (row, choice(choices[index], Some(index) == selected)))
            .collect()
    };
    let mut tab = shown(0..5, None);
    tab.push((
        37,
        "❯\u{a0}/color  [red|blue|green|yellow|purple|orange|pink|cyan|default]".into(),
    ));
    assert_rows(capture.screen("color tab"), &tab, "/color tab");
    assert_drawn_cursor(capture.screen("color tab"), 37, 9, "/color tab");
    assert_rows(
        capture.screen("color down"),
        &shown(0..5, Some(0)),
        "/color down",
    );
    assert_rows(
        capture.screen("color wrap"),
        &shown(0..5, Some(0)),
        "/color wraps",
    );
    assert_rows(
        capture.screen("color up"),
        &shown(4..9, Some(8)),
        "/color up wraps",
    );
    let mut chosen = blank(31..=35);
    chosen.push((37, "❯\u{a0}/color default".into()));
    assert_rows(
        capture.screen("color chosen"),
        &chosen,
        "/color tab inserts the choice",
    );
    assert_drawn_cursor(capture.screen("color chosen"), 37, 16, "/color chosen");
    let refusal = "  ⎿ \u{a0}\"mauve\" isn't an available color. Options: red, blue, green, yellow, purple, orange, pink, cyan, default";
    let refused = [
        (14, "∷ /radio is not available in Ryuzi.".to_string()),
        (15, String::new()),
        (16, "❯ /color mauve".into()),
        (17, refusal.into()),
        (37, "❯\u{a0}".into()),
    ];
    assert_rows(capture.screen("mauve enter"), &refused, "/color mauve");
    // The transcript shows the line with one space; the history keeps it as typed. Under
    // /upgrade's notice, its arguments follow, as under the comparator's refusal.
    let spaced = [
        (18, String::new()),
        (19, "❯ /color mauve".into()),
        (20, refusal.into()),
        (21, String::new()),
        (22, "∷ Unknown command: /hlp. Did you mean /help?".into()),
        (23, String::new()),
        (24, "∷ Args from unknown skill: me  now".into()),
        (25, String::new()),
        (26, "∷ /upgrade is not available in Ryuzi.".into()),
        (27, String::new()),
        (28, "∷ Args from /upgrade: now".into()),
        (29, String::new()),
        (37, "❯\u{a0}".into()),
    ];
    assert_rows(
        capture.screen("upgrade spaced enter"),
        &spaced,
        "two spaces after the name",
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(
        history(&probe),
        [
            "/upgrade",
            "/extra-usage",
            "/feedback",
            "/mobile now",
            "/radio",
            "/color mauve",
            "/color  mauve",
            "/hlp  me  now",
            "/upgrade  now"
        ]
    );
    assert_profile(&probe, &["history.jsonl"], "hidden and hosted");
    probe.assert_no_provider_request();
}

/// The launch of a discovery fixture whose name starts with `name`.
fn launch_of<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str().starts_with(name))
        .unwrap_or_else(|| panic!("no launch {name}"))
}

/// A fixture step's input as a harness step: its text, with the fixture's invented secrets
/// written out, or its keys.
fn replayed(step: &Json) -> Step {
    let label = step["label"].str();
    let input = &step["input"];
    match input.get("text") {
        Some(typed) => text(label, &invented(typed.str())),
        None => {
            let names = input["keys"].strings();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            keys(label, &names)
        }
    }
}

/// `text` with the placeholders of fixtures/discovery/slash-args-row-120x40.json written out.
fn invented(text: &str) -> String {
    text.replace(
        "{fakeAnthropicKey}",
        &["sk-ant-", "PROBE0FAKE0TOKEN0000"].concat(),
    )
    .replace(
        "{fakeGithubToken}",
        &["ghp_", "PROBE0FAKE0TOKEN0000000000"].concat(),
    )
    .replace("{fakeAwsKeyId}", &["AKIA", "PROBEFAKE0000000"].concat())
    .replace("{fakeBearerValue}", "PROBE0FAKE0TOKEN00")
}

/// A step's changed rows from `first` to `last`, with the full-width rule written out and each
/// row passed through `shown`; `None` from `shown` leaves the row out.
fn changed(
    step: &Json,
    (first, last): (usize, usize),
    columns: usize,
    shown: impl Fn(&str) -> Option<String>,
) -> Vec<(usize, String)> {
    let Json::Object(rows) = &step["rowsChanged"] else {
        panic!("rowsChanged is not an object");
    };
    rows.iter()
        .filter_map(|(row, text)| {
            let row: usize = row.parse().unwrap();
            let text = text.str().replace("{ruleFullWidth}", &rule(columns));
            // The fixtures trim trailing white space, the empty prompt's no-break space too.
            let text = match text.as_str() {
                "❯" => "❯\u{a0}".to_string(),
                _ => text,
            };
            ((first..=last).contains(&row))
                .then(|| shown(&text).map(|text| (row, text)))
                .flatten()
        })
        .collect()
}

/// The comparator's refusal reason for a command it is not set up for, as Ryuzi words it: the
/// not-available line of ADR 0038 (D37); every other row as the comparator draws it.
fn as_ryuzi(text: &str) -> Option<String> {
    let refused = [
        " needs a {assistantName} subscription.",
        " isn't available while ",
    ];
    let reason = text
        .strip_prefix("∷ /")
        .filter(|rest| refused.iter().any(|words| rest.contains(words)));
    Some(match reason {
        Some(rest) => {
            let name = rest.split(' ').next().unwrap_or_default();
            format!("∷ /{name} is not available in Ryuzi.")
        }
        None => invented(text),
    })
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn each_refusal_names_its_arguments_with_secrets_masked() {
    // fixtures/discovery/slash-args-row-120x40.json, launches 2, 6 and 7, with ADR 0038's line
    // in place of each refusal's reason (D37); a line that holds a secret-like argument stays
    // out of history.jsonl. Then a hidden exact-name built-in typed with an argument, which the
    // comparator runs (launch 8): Ryuzi adds no arguments row for it.
    let fixture = common::fixture("discovery/slash-args-row-120x40.json");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut expected_history: Vec<String> = Vec::new();
    for (name, before) in [
        ("launch 2", None),
        ("launch 6", Some("launch 5")),
        ("launch 7", Some("launch 6")),
    ] {
        let launch = launch_of(&fixture, name);
        let fixture_steps = launch["steps"].array();
        let mut steps = vec![composer()];
        for step in fixture_steps {
            if let Some(typed) = step["input"].get("text") {
                let label = step["label"].str();
                steps.push(text(&format!("type {label}"), &invented(typed.str())));
                // The last line of the draft also identifies the wrapped argument case.
                steps.push(wait_for(label, &invented(step["rowsChanged"]["37"].str())));
            } else {
                steps.push(replayed(step));
            }
        }
        steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
        let capture = probe.launch(&workspace, (120, 40), &steps);
        for step in fixture_steps {
            let label = step["label"].str();
            let rows = changed(step, (4, 38), 120, as_ryuzi);
            assert_rows(capture.screen(label), &rows, &format!("{name} {label}"));
        }
        assert_eq!(capture.exit_code(), 0, "{name}");
        let after = launch["historyAfterLaunch"].strings();
        let earlier = before.map_or_else(Vec::new, |before| {
            launch_of(&fixture, before)["historyAfterLaunch"].strings()
        });
        expected_history.extend(after[earlier.len()..].iter().cloned());
    }
    assert_eq!(history(&probe), expected_history);
    let steps = [
        composer(),
        text("agents", "/agents now"),
        keys("agents enter", &["Enter"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let screen = capture.screen("agents enter");
    for index in 4..36 {
        assert!(
            !row(screen, index).starts_with("∷ Args from"),
            "row {index}: {}",
            row(screen, index)
        );
    }
    // /agents runs, printing its notice, and keeps its line (launch 8, historyAfterLaunch).
    assert!(launch_of(&fixture, "launch 8")["historyAfterLaunch"]
        .strings()
        .contains(&"/agents now".to_owned()));
    expected_history.push("/agents now".to_owned());
    assert_eq!(history(&probe), expected_history);
    assert_profile(&probe, &["history.jsonl"], "refusals");
    probe.assert_no_provider_request();
}

/// A menu entry's first row in the comparator's fixture, as Ryuzi draws it at `column`.
fn at_column(row: &str, column: usize) -> String {
    let selected = row.starts_with("  ❯ ");
    let rest = row
        .strip_prefix("  ❯ ")
        .or_else(|| row.strip_prefix("    "))
        .unwrap_or_else(|| panic!("no marker in {row:?}"));
    let (label, description) = rest
        .split_once("  ")
        .unwrap_or_else(|| panic!("no description in {row:?}"));
    entry(selected, label, description.trim_start(), column)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn nested_and_indented_front_matter_in_the_menu() {
    // fixtures/discovery/front-matter-nesting-120x40.json, the command rows: a description
    // nested under another key is not read, nor is any key when one is indented under a plain
    // value; a front matter indented all alike, or by a tab, is read. The fixture's column is
    // 32 (a bundled skill's name); Ryuzi's is 23. The @ rows of its agents show absolute paths,
    // which depend on the run directory, and are checked by the agents adapter's tests.
    let fixture = common::fixture("discovery/front-matter-nesting-120x40.json");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let Json::Object(files) = &fixture["contributions"]["profile"] else {
        panic!("no profile files");
    };
    for (name, content) in files {
        let path = probe.profile.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content.str()).unwrap();
    }
    let commands: Vec<&Json> = fixture["launches"][0]["steps"]
        .array()
        .iter()
        .filter(|step| step["label"].str().starts_with("c-fm-"))
        .collect();
    let mut steps = vec![composer()];
    for step in &commands {
        let label = step["label"].str();
        steps.push(text(&format!("{label} query"), step["input"]["text"].str()));
        steps.push(wait_for(label, &format!("❯ {}", step["selected"].str())));
        steps.push(cleared(&format!("{label} cleared"), 12));
    }
    steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
    let capture = probe.launch(&workspace, (120, 40), &steps);
    for step in &commands {
        let label = step["label"].str();
        let selected = step["selected"].str();
        let Json::Object(rows) = &step["rowsChanged"] else {
            panic!("rowsChanged is not an object");
        };
        let shown = rows
            .iter()
            .map(|(_, text)| text.str())
            .find(|text| text.starts_with(&format!("  ❯ {selected} ")))
            .unwrap_or_else(|| panic!("{label}: no selected row"));
        assert_listed(capture.screen(label), 35, &at_column(shown, COLUMN), label);
    }
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn wide_and_emoji_descriptions_in_the_menu() {
    // fixtures/discovery/menu-wide-descriptions-120x40.json and -80x24.json: descriptions cut in
    // cells, a wide character never split. A user command with a 25-cell name holds Ryuzi's
    // column at the fixture's 32. The rows of /wide-zwj are left out: the console host keeps only
    // the first code point of each joined sequence, so they show neither program's measure, and
    // the later code points Ryuzi writes land past the row's end. /wide-zwj gets two letters in
    // place of each sequence, so that its entry keeps its two rows and the windows their shape.
    for (size, name) in [((120, 40), "120x40"), ((80, 24), "80x24")] {
        let (columns, rows) = size;
        let fixture = common::fixture(&format!("discovery/menu-wide-descriptions-{name}.json"));
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let Json::Object(files) = &fixture["contributions"]["profile"] else {
            panic!("no profile files");
        };
        let anchor = (
            "commands/column-anchor-for-a-test.md".to_string(),
            Json::String("---\ndescription: Holds the column\n---\nSay anchor.\n".into()),
        );
        for (file, content) in files.iter().chain([&anchor]) {
            let path = probe.profile.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let content = content
                .str()
                .replace("👨\u{200d}👩\u{200d}👧", "FM")
                .replace("🇯🇵", "JP")
                .replace("👍🏽", "TU");
            fs::write(path, content).unwrap();
        }
        let checked: Vec<&Json> = fixture["launches"][0]["steps"]
            .array()
            .iter()
            .filter(|step| step["label"].str() != "w-wide-zwj")
            .collect();
        let zwj = ["/wide-zwj", "👨", "🇯", "Family"];
        let listed = |step: &Json| {
            changed(step, (rows - 9, rows - 5), columns, |text| {
                (!zwj.iter().any(|mark| text.contains(mark))).then(|| text.to_owned())
            })
        };
        // The footer names its shortcuts only under an empty draft.
        let empty = [(rows - 1, DEFAULT_FOOTER.to_owned())];
        let mut steps = vec![composer()];
        for step in &checked {
            if step["input"].get("afterDraft").is_some() {
                let clear = cleared(&format!("{} cleared", step["label"].str()), 12);
                steps.extend(drawn_rows(clear, &empty, rows));
            }
            steps.extend(drawn_rows(replayed(step), &listed(step), rows));
        }
        steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
        let capture = probe.launch(&workspace, size, &steps);
        for step in &checked {
            let label = step["label"].str();
            assert_rows(
                capture.screen(label),
                &listed(step),
                &format!("{name} {label}"),
            );
        }
        assert_eq!(capture.exit_code(), 0);
        probe.assert_no_provider_request();
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn folder_suggestions_from_the_mention_list() {
    // fixtures/discovery/mention-folder-insert-120x40.json and -80x24.json, outside git: a
    // suggestion written whole, by Tab or Enter, is followed by one space and closes the list;
    // Tab writes a shared prefix longer than the query with no space and keeps the list and its
    // selection. Launch 2 runs in the mention-keys workspace, launch 3 in a second workspace.
    for (size, name) in [((120, 40), "120x40"), ((80, 24), "80x24")] {
        let (columns, rows) = size;
        let fixture = common::fixture(&format!("discovery/mention-folder-insert-{name}.json"));
        let probe = Probe::new();
        let first = probe.dir("ws");
        let second = probe.dir("ws2");
        keys_workspace(&first);
        mention_workspace(&second);
        probe.seed_profile(&[&first, &second]);
        for (index, workspace) in [(0, &first), (1, &second)] {
            let launch = &fixture["launches"][index];
            let fixture_steps = launch["steps"].array();
            // A step's changed rows but the two tied files'.
            let expected = |step: &Json| {
                changed(step, (rows - 9, rows - 3), columns, |text| {
                    (!text.contains("{tiedFile")).then(|| text.to_owned())
                })
            };
            let mut steps = vec![composer()];
            for step in fixture_steps {
                if step["input"].get("afterDraft").is_some() {
                    steps.push(cleared(&format!("{} cleared", step["label"].str()), 24));
                }
                // The list can settle after the draft, so each step waits for its rows.
                steps.extend(drawn_rows(replayed(step), &expected(step), rows));
            }
            steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
            let capture = probe.launch(workspace, size, &steps);
            let tied = ["src\\app\\util.rs", "src\\app\\main.rs"];
            for step in fixture_steps {
                let label = step["label"].str();
                let context = format!("{name} {label}");
                let screen = capture.screen(label);
                let expected = expected(step);
                assert_rows(screen, &expected, &context);
                // The two files the query matches equally well, in either order.
                let Json::Object(changes) = &step["rowsChanged"] else {
                    panic!("rowsChanged is not an object");
                };
                let mut drawn: Vec<String> = changes
                    .iter()
                    .filter(|(_, text)| text.str().contains("{tiedFile"))
                    .map(|(at, text)| {
                        let shown = row(screen, at.parse().unwrap());
                        let marker = &text.str()[..text.str().find('+').unwrap()];
                        assert!(shown.starts_with(marker), "{context}: {shown:?}");
                        shown.trim_start_matches([' ', '❯', '+']).to_owned()
                    })
                    .collect();
                drawn.sort();
                if !drawn.is_empty() {
                    let mut both = tied.map(String::from).to_vec();
                    both.sort();
                    assert_eq!(drawn, both, "{context}: tied files");
                }
                let cursor = &step["drawnCursor"];
                let at = |key: &str| usize::try_from(cursor[key].integer()).unwrap();
                assert_drawn_cursor(screen, at("row"), at("column"), &context);
            }
            assert_eq!(capture.exit_code(), 0, "{name}");
        }
        probe.assert_no_provider_request();
    }
}

/// fixtures/terminal/suggestion-queue-keys-120x40.json, lists-ctrl: Ctrl+N and Ctrl+P move the
/// open command menu and @ list as Down and Up do, across both ends, Tab accepts the selected
/// entry, the no-match row passes Ctrl+P to the history, and Ctrl+P after Ctrl+X does nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_keys_lists_ctrl() {
    replay_suggestion_lists("lists-ctrl");
}

/// suggestion-queue-keys-120x40.json, lists-arrow: the same walk with Down and Up.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_keys_lists_arrow() {
    replay_suggestion_lists("lists-arrow");
}

/// A recorded row with its placeholders filled in, without trailing spaces.
fn expand_row(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find('}').unwrap() + at;
        match &rest[at + 1..end] {
            "ruleFullWidth" => out.push_str(&rule(120)),
            name => {
                let n: usize = name
                    .strip_prefix("padTo")
                    .expect("a placeholder")
                    .parse()
                    .unwrap();
                out.push_str(&" ".repeat(n - out.chars().count()));
            }
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.trim_end().to_owned()
}

/// The rows of a 40-row screen, without trailing spaces.
fn screen_rows(screen: &Json) -> Vec<(usize, String)> {
    (0..40)
        .map(|at| {
            (
                at,
                row(screen, at).replace('\u{a0}', " ").trim_end().to_owned(),
            )
        })
        .collect()
}

/// The recorded rows of `step` as a whole screen, blank where nothing is recorded.
fn recorded_rows(step: &Json) -> Vec<(usize, String)> {
    let Json::Object(recorded) = &step["rows"] else {
        panic!("rows")
    };
    let mut rows = blank(0..=39);
    for (at, text) in recorded {
        rows[at.parse::<usize>().unwrap()].1 = expand_row(text.str());
    }
    rows
}

/// The rows from the rule above the draft to the rule under it.
fn draft_rows(rows: &[(usize, String)]) -> Vec<(usize, String)> {
    let rules: Vec<usize> = (0..rows.len())
        .filter(|&at| rows[at].1.starts_with('─'))
        .collect();
    rows[rules[rules.len() - 2]..=rules[rules.len() - 1]].to_vec()
}

/// The list rows right above the rule over the draft: entries, or the no-match row.
fn list_rows(rows: &[(usize, String)]) -> Vec<String> {
    let starts = ["  ❯ ", "    /", "    +", "    *", "  No commands match"];
    let mut list: Vec<String> = rows[..draft_rows(rows)[0].0]
        .iter()
        .rev()
        .take_while(|(_, text)| starts.iter().any(|start| text.starts_with(start)))
        .map(|(_, text)| text.clone())
        .collect();
    list.reverse();
    list
}

/// The label of a list row: its text after the marker, up to the description.
fn entry_label(text: &str) -> String {
    text[text.char_indices().nth(4).unwrap().0..]
        .split("  ")
        .next()
        .unwrap()
        .to_owned()
}

/// Where the selection of a list window is: counted from the list's start in a window that
/// starts with the entry the list opened with, else from its end.
#[derive(Debug)]
enum Selected {
    Start(usize),
    End(usize),
}

fn selected(list: &[String], first: &str) -> Option<Selected> {
    let marker = list.iter().position(|text| text.starts_with("  ❯ "))?;
    Some(match entry_label(&list[0]) == first {
        true => Selected::Start(marker),
        false => Selected::End(list.len() - 1 - marker),
    })
}

/// Whether Ryuzi's `list`, opened with `first`, holds the recorded selection. A list shorter
/// than the five rows of a window is whole, so a place from its end is known at its top too.
fn holds(list: &[String], first: &str, recorded: &Selected) -> bool {
    let Some(marker) = list.iter().position(|text| text.starts_with("  ❯ ")) else {
        return false;
    };
    let top = entry_label(&list[0]) == first;
    match *recorded {
        Selected::Start(at) => top && marker == at,
        Selected::End(at) => (!top || list.len() < 5) && list.len() - 1 - marker == at,
    }
}

/// Replays `name` of fixtures/terminal/suggestion-queue-keys-120x40.json: two prompts seed the
/// history, then each recorded step's input and its snapshot. The rows from the rule above the
/// draft to the rule under it, the drawn cursor and the no-match row are compared as recorded,
/// an open list by where its selection is (Ryuzi's commands and agents differ from the
/// reference's), and Tab on the @ list by the entry Ryuzi had selected.
fn replay_suggestion_lists(name: &str) {
    let fixture = common::fixture("terminal/suggestion-queue-keys-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .expect("the case");
    let replies = case["replies"].strings();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    for file in ["alpha.txt", "bravo.txt", "charlie.txt"] {
        fs::write(ws.join(file), format!("{file}\n")).unwrap();
    }
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let mut args = vec!["--reply".to_owned(), "ok".to_owned()];
    for (index, reply) in replies.iter().enumerate() {
        let path = root.join(format!("reply{index}.sse"));
        fs::write(&path, text_script(&format!("msg_{index}"), reply)).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &args);
    let mut steps = vec![composer()];
    for (index, prompt) in ["alpha one", "bravo two"].iter().enumerate() {
        steps.push(text(&format!("seed-{index}"), prompt));
        steps.push(keys(&format!("seed-{index}-enter"), &["Enter"]));
        let reply = format!("● {}", replies[index]);
        steps.push(wait_for(&format!("seed-{index}-reply"), &reply));
    }
    let recorded = case["steps"].array();
    for (index, step) in recorded.iter().enumerate() {
        let inputs = step["input"].array();
        for (at, input) in inputs.iter().enumerate() {
            let label = match at + 1 == inputs.len() {
                true => format!("step-{index}"),
                false => format!("step-{index}-{at}"),
            };
            steps.push(match input.get("text") {
                Some(typed) => text(&label, typed.str()),
                None => {
                    let names = input["keys"].strings();
                    keys(
                        &label,
                        &names.iter().map(String::as_str).collect::<Vec<_>>(),
                    )
                }
            });
        }
    }
    steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
    let capture = probe.launch_with(
        &[],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    let (mut first, mut shown_first) = (String::new(), String::new());
    let mut was_selected: Option<String> = None;
    for (index, step) in recorded.iter().enumerate() {
        let context = format!("{name}: {}", step["after"].str());
        let screen = capture.screen(&format!("step-{index}"));
        let (want, shown) = (recorded_rows(step), screen_rows(screen));
        let (want_list, list) = (list_rows(&want), list_rows(&shown));
        let opened = step["input"]
            .array()
            .iter()
            .any(|input| matches!(input.get("text").map(Json::str), Some("/" | "@")));
        if opened {
            first = entry_label(&want_list[0]);
            shown_first = entry_label(&list[0]);
        }
        let mut want_draft = draft_rows(&want);
        let mut cursor = (
            step["drawnCursor"]["row"].integer() as usize,
            step["drawnCursor"]["column"].integer() as usize,
        );
        if want_list.is_empty() && want_draft[1].1.starts_with("❯ @") {
            // Tab completes the selected entry: a path, or an agent's label in quotes.
            let label = was_selected.take().expect("an entry selected before Tab");
            let draft = match label.strip_prefix("* ") {
                Some(agent) => format!("❯ @\"{agent}\""),
                None => format!("❯ @{}", label.trim_start_matches("+ ")),
            };
            cursor.1 = draft.chars().count() + 1;
            want_draft[1].1 = draft;
        }
        assert_eq!(draft_rows(&shown), want_draft, "{context}: draft rows");
        assert_drawn_cursor(screen, cursor.0, cursor.1, &context);
        match want_list.first() {
            None => assert_eq!(list, Vec::<String>::new(), "{context}: no list"),
            Some(row) if row.starts_with("  No commands match") => {
                assert_eq!(list, want_list, "{context}: the no-match row")
            }
            Some(_) => match selected(&want_list, &first) {
                Some(want) => {
                    assert!(
                        holds(&list, &shown_first, &want),
                        "{context}: {want:?} in {list:#?}"
                    )
                }
                None => assert!(
                    !list.iter().any(|text| text.starts_with("  ❯ ")),
                    "{context}: nothing selected in {list:#?}"
                ),
            },
        }
        was_selected = list
            .iter()
            .find(|text| text.starts_with("  ❯ "))
            .map(|text| entry_label(text));
    }
    assert_eq!(capture.exit_code(), 0, "{name}");
}
