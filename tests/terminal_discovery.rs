//! Discovering and dismissing a command or a mention on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the C03 discovery fixtures after Ryuzi's identity
//! substitutions (seams S2 and S4): the command menu, its filters, Tab and aliases, its
//! dismissal and negative paths, user and project commands, the @ list outside and inside git,
//! and both renderers.
//!
//! Ryuzi ships none of the comparator's bundled skills, whose rows the fixtures say show only
//! sorting and rendering, and has no agents yet (M6): its lists are the fixtures' without those
//! rows, and its description column follows the fixtures' rule from its own commands (23 cells,
//! from /auto-mode-setup and /team-onboarding). Rows that depend on an Active Model are blank
//! (ADR 0018); submitting a prompt waits for M2 (ADR 0007).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::shell::{
    assert_drawn_cursor, assert_rows, ending_at, keys, keys_apart, row, sleep, text, tree,
    wait_exit, wait_for, Capture, Probe, Step, PRODUCT, TEMPORARY, VERSION,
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
const BUILT_INS: [(&str, &str); 62] = [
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
    ("/feedback", "Send feedback to Anthropic or report a bug"),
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
    ("/login", "Switch Anthropic accounts"),
    ("/logout", "Sign out from your Anthropic account"),
    ("/mcp", "Manage MCP servers"),
    ("/memory", "Edit AGENTS.md files and memory settings"),
    ("/mobile", "Show QR code to download the Claude mobile app"),
    ("/model", "Switch model"),
    ("/output-style", "List output styles or switch to one"),
    ("/permissions", "Manage allow and deny tool permission rules"),
    ("/plan", "Turn on plan mode or view the plan"),
    ("/plugin", "Manage Ryuzi plugins"),
    ("/powerup", "Learn Ryuzi features in short lessons"),
    ("/radio", "Listen to Claude FM lo-fi radio"),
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
        "/init",
        "Initialize a new AGENTS.md file with codebase documentation",
    ),
    ("/insights", "Generate a report analyzing your Ryuzi sessions"),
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
fn the_command_menu_in_the_fullscreen_renderer() {
    // fixtures/discovery/slash-menu-120x40.json
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps = vec![composer(), text("open", "/"), keys("up", &["Up"])];
    steps.push(keys("down", &["Down"]));
    steps.push(keys("clear", &["Down"; 8]));
    steps.push(keys("esc", &["Esc"]));
    steps.push(keys("exit", &["Ctrl+C", "Ctrl+C"]));
    steps.push(wait_exit("exited"));
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let first = [
        "/add-dir",
        "/auto-mode-setup",
        "/autocompact",
        "/background",
        "/branch",
    ];
    let mut open = from(31, &entries(&first, Some(0), COLUMN));
    open.extend(composer_rows((120, 40), "/"));
    assert_rows(capture.screen("open"), &open, "120x40 open");
    assert_drawn_cursor(capture.screen("open"), 37, 3, "120x40 open");
    let last = [
        "/workflows",
        "/init",
        "/insights",
        "/statusline",
        "/team-onboarding",
    ];
    let up = from(31, &entries(&last, Some(4), COLUMN));
    assert_rows(capture.screen("up"), &up, "120x40 up wraps to the last");
    assert_rows(
        capture.screen("down"),
        &open,
        "120x40 down wraps to the first",
    );
    // /cd sorts before /clear; at column 23 every description takes one row.
    let middle = ["/bug", "/cd", "/clear", "/color", "/compact"];
    let clear = from(31, &entries(&middle, Some(2), COLUMN));
    assert_rows(
        capture.screen("clear"),
        &clear,
        "120x40 /clear in the middle row",
    );
    let mut closed = blank(31..=35);
    closed.extend(composer_rows((120, 40), "/"));
    assert_rows(capture.screen("esc"), &closed, "120x40 esc");
    assert_drawn_cursor(capture.screen("esc"), 37, 3, "120x40 esc");
    assert_eq!(capture.exit_code(), 0);
    assert_profile(&probe, &[], "120x40");

    // fixtures/discovery/slash-menu-80x24.json: cells 23-77 hold a description.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let steps = [
        composer(),
        text("open", "/"),
        keys("up", &["Up"]),
        keys("down", &["Down"]),
        keys("down3", &["Down"; 3]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (80, 24), &steps);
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
    assert_rows(capture.screen("open"), &open, "80x24 open");
    assert_drawn_cursor(capture.screen("open"), 21, 3, "80x24 open");
    // /init takes two rows; cut at the top of the window, it is left out.
    let up = vec![
        (15, String::new()),
        (
            16,
            entry(false, "/insights", described("/insights"), COLUMN),
        ),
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
    assert_rows(capture.screen("up"), &up, "80x24 up");
    assert_rows(capture.screen("down"), &open, "80x24 down");
    // The comparator's window: at most half its rows above the selected entry, then what fits
    // below, then more above. /branch below /background takes two rows and does not fit, so
    // /add-dir fills the top row (differential of P04 wave 7, menu80 walk03).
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
    assert_rows(capture.screen("down3"), &background, "80x24 /background");
    assert_profile(&probe, &[], "80x24");
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn filtering_tab_and_aliases() {
    // fixtures/discovery/filter-and-help.json, aliases.json and argument-commands.json, without
    // the bundled skill rows.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let steps = [
        composer(),
        text("he", "/he"),
        keys("down6", &["Down"; 6]),
        keys("down7", &["Down"]),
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
    let matches = [
        "/help",
        "/theme",
        "/rewind",
        "/tasks",
        "/fork",
        "/subtask",
        "/team-onboarding",
    ];
    let mut he = from(31, &entries(&matches[..5], Some(0), COLUMN));
    he.extend(composer_rows((120, 40), "/he"));
    assert_rows(capture.screen("he"), &he, "/he");
    assert_drawn_cursor(capture.screen("he"), 37, 5, "/he");
    let down6 = from(31, &entries(&matches[2..], Some(4), COLUMN));
    assert_rows(capture.screen("down6"), &down6, "/he down 6");
    assert_rows(capture.screen("down7"), &he, "/he wraps to /help");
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
        text("x", "x"),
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
    let steps = [
        composer(),
        text("open", "/"),
        keys("user", &["Down"; 58]),
        keys("project", &["Down"; 4]),
        keys("esc", &["Esc"]),
        keys("emptied", &["Backspace"]),
        text("dep", "/dep"),
        keys("dep tab", &["Tab"]),
        keys("dep cleared", &["Backspace"; 8]),
        text("zz", "/zz"),
        keys("zz cleared", &["Backspace"; 3]),
        text("front", "/front"),
        keys("front tab", &["Tab"]),
        keys("front cleared", &["Backspace"; 20]),
        text("frontend f", "/frontend:f"),
        keys("frontend f cleared", &["Backspace"; 11]),
        text("rev", "/rev"),
        keys("rev tab", &["Tab"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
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
    assert_rows(
        capture.screen("user"),
        &from(31, &user_rows),
        "user commands",
    );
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
    assert_rows(
        capture.screen("project"),
        &from(31, &project_rows),
        "project commands",
    );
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
    assert_rows(capture.screen("dep"), &dep, "/dep");
    let dep_tab = [(37, "❯\u{a0}/deploy  [environment] [--dry-run]".into())];
    assert_rows(capture.screen("dep tab"), &dep_tab, "/dep tab");
    assert_drawn_cursor(capture.screen("dep tab"), 37, 10, "/dep tab");
    let zz = [(
        35,
        entry(
            true,
            "/zz-plain",
            "Summarize the probe notes in one paragraph. (user)",
            column,
        ),
    )];
    assert_rows(capture.screen("zz"), &zz, "/zz");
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
    assert_rows(capture.screen("front"), &front, "/front");
    let front_tab = [(37, "❯\u{a0}/frontend:component  <name>".into())];
    assert_rows(capture.screen("front tab"), &front_tab, "/front tab");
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
    assert_rows(capture.screen("frontend f"), &frontend_f, "/frontend:f");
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
    assert_rows(capture.screen("rev"), &rev, "/rev keeps the user copy");
    assert_rows(
        capture.screen("rev tab"),
        &[(37, "❯\u{a0}/review-pr".into())],
        "/rev tab",
    );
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
    // one launch: what a submitted mention sends needs a Provider (M2, ADR 0007).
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

/// PATH with git on it, as the git fixtures ran.
fn with_git() -> Vec<(&'static str, String)> {
    vec![(
        "PATH",
        format!(r"C:\Windows\System32;C:\Windows;{}", git_folder().display()),
    )]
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
        text("src", "@src"),
        keys("src down", &["Down"]),
        keys("src tab", &["Tab"]),
        keys("src esc", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &with_git());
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

    // fixtures/discovery/git-subfolder-and-worktree-120x40.json, the repository subfolder.
    let probe = Probe::new();
    let repo = probe.dir("run/repo");
    mention_workspace(&repo);
    let sub = repo.join("sub");
    let files = [
        (
            repo.join(".ryuzi/commands/root-cmd.md"),
            "---\ndescription: Root project command\n---\nRoot.\n",
        ),
        (sub.join("sub-notes.txt"), "sub notes\n"),
        (sub.join("deep/leaf.rs"), "fn leaf() {}\n"),
        (
            sub.join(".ryuzi/commands/sub-cmd.md"),
            "---\ndescription: Sub project command\n---\nSub.\n",
        ),
    ];
    for (path, content) in &files {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    init_repository(&probe, &repo);
    commit_all(&probe, &repo, "Add probe workspace");
    probe.seed_profile(&[&repo, &sub]);
    let steps = [
        composer(),
        text("at", "@"),
        keys("at cleared", &["Esc", "Backspace"]),
        text("read", "@READ"),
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
        keys("notes cleared", &["Backspace"; 6]),
        text("root", "/root-c"),
        keys("root cleared", &["Backspace"; 7]),
        text("sub", "/sub-c"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &sub, (120, 40), &steps, &with_git());
    let top = [".ryuzi\\", "deep\\", "sub-notes.txt"];
    assert_rows(capture.screen("at"), &list(35, &top, None), "subfolder @");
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
    let root = [(
        35,
        entry(true, "/root-cmd", "Root project command (project)", COLUMN),
    )];
    assert_rows(capture.screen("root"), &root, "the root's project command");
    let sub_cmd = [(
        35,
        entry(true, "/sub-cmd", "Sub project command (project)", COLUMN),
    )];
    assert_rows(
        capture.screen("sub"),
        &sub_cmd,
        "the subfolder's project command",
    );

    // The linked worktree, whose .git is a file.
    let probe = Probe::new();
    let main = probe.dir("run/main");
    mention_workspace(&main);
    let command = main.join(".ryuzi/commands/probe-cmd.md");
    fs::create_dir_all(command.parent().unwrap()).unwrap();
    fs::write(
        &command,
        "---\ndescription: Probe project command\n---\nSay the word probe.\n",
    )
    .unwrap();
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
    let steps = [
        composer(),
        text("at", "@"),
        keys("at cleared", &["Esc", "Backspace"]),
        text("app", "@app"),
        keys("app cleared", &["Backspace"; 4]),
        text("read", "@READ"),
        keys("read cleared", &["Backspace"; 5]),
        text("probe", "/probe-c"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &wt, (120, 40), &steps, &with_git());
    let top = [".git", ".gitignore", ".ryuzi\\", "docs\\", "notes.txt"];
    assert_rows(capture.screen("at"), &list(35, &top, None), "worktree @");
    let app = ["src/app\\", "src/app/main.rs", "src/app/util.rs"];
    assert_rows(
        capture.screen("app"),
        &list(35, &app, None),
        "worktree @app",
    );
    assert_rows(
        capture.screen("read"),
        &list(35, &["README.md"], None),
        "worktree @READ",
    );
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
    let mut open = vec![(5, rule(120)), (6, "❯\u{a0}/".to_string()), (7, rule(120))];
    open.extend(from(8, &entries(&classic[..19], Some(0), COLUMN)));
    open.push((27, "    ↓ 42 more".into()));
    assert_rows(capture.screen("open"), &open, "classic open");
    assert_drawn_cursor(capture.screen("open"), 6, 3, "classic open");
    let mut up = from(8, &entries(&classic[42..], Some(18), COLUMN));
    up.push((27, "    ↑ 42 more".into()));
    assert_rows(capture.screen("up"), &up, "classic up");
    assert_rows(capture.screen("down"), &open, "classic down");
    let closed = [
        (6, "❯\u{a0}/".to_string()),
        (7, rule(120)),
        (8, String::new()),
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
        &[(8, String::new())],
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
    open.push((19, "    ↓ 50 more".into()));
    assert_rows(capture.screen("open"), &open, "classic 80x24 open");
    probe.assert_no_provider_request();
}
