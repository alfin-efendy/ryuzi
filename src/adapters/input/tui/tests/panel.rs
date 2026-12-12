//! The /permissions panel and /add-dir, driven through the shell's input step at 120x40
//! (fixtures/settings/permissions-panel-120x40.json, permissions-panel-flows-120x40.json and
//! add-dir-120x40-and-print.json), with Ryuzi's name and project directory (ADR 0001, ADR 0005)
//! and without the Auto mode tab (ADR 0025, ADR 0041).

use super::*;
use crate::adapters::input::tui::permissions::Files;
use crate::domain::context::{environment_text, Context, Environment};
use crate::domain::permission::{Kind, Launch, Source, SourceSettings};

const TABS: &str = "  Permissions  Recently blocked   Allow   Ask   Deny   Workspace";
const SEARCH_FOOTER: &str = "  ↓ to navigate · ←/→ to switch · / to search · Esc to close";
const LIST_FOOTER: &str =
    "  ↑/↓ to navigate · ←/→ to switch · / to search · Enter to select · Esc to close";

fn overline() -> String {
    "▔".repeat(WIDTH)
}

/// The changes the panel saved, each as '{change} {source} {kind} {rule}' or 'remember {folder}'.
type FileLog = Arc<Mutex<Vec<String>>>;

struct MemoryFiles(FileLog);

impl Files for MemoryFiles {
    fn add_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), String> {
        let line = format!("add {source:?} {} {}", kind.name(), rule.text());
        self.0.lock().unwrap().push(line);
        Ok(())
    }

    fn delete_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), String> {
        let line = format!("delete {source:?} {} {}", kind.name(), rule.text());
        self.0.lock().unwrap().push(line);
        Ok(())
    }

    fn remember_directory(&mut self, folder: &Path) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .push(format!("remember {}", folder.display()));
        Ok(())
    }
}

fn rule(text: &str) -> Rule {
    Rule::parse(text).unwrap()
}

/// The comparator's seeded case: a rule of each kind in each settings file, and a command-line
/// allow and deny rule.
fn seeded() -> (Launch, Vec<(Source, SourceSettings)>) {
    let launch = Launch {
        allow: vec![rule("Bash(echo cli-allow)")],
        deny: vec![rule("Bash(echo cli-deny)")],
        ..Launch::default()
    };
    let sources = [
        (Source::User, "user"),
        (Source::Project, "project"),
        (Source::Local, "local"),
    ]
    .map(|(source, name)| {
        let settings = SourceSettings {
            allow: vec![rule(&format!("Bash(echo {name}-allow)"))],
            ask: vec![rule(&format!("Bash(echo {name}-ask)"))],
            deny: vec![rule(&format!("Bash(echo {name}-deny)"))],
            ..SourceSettings::default()
        };
        (source, settings)
    });
    (launch, sources.to_vec())
}

/// A shell in D:\p\ws whose Session runs under the rules of `launch` and `sources`, whose panel
/// saves into a log, with `files` for the Session's effects to find (a file's folder exists).
fn panel_shell<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    (launch, sources): (Launch, Vec<(Source, SourceSettings)>),
    files: Vec<(PathBuf, Vec<u8>)>,
    context: Option<Context>,
) -> (Shell<'a>, ToolRecord, FileLog) {
    let sources: Vec<(Source, &SourceSettings)> = sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let policy = Policy::new(&launch, &sources, true);
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: None,
    };
    let provider = anthropic().turns(turns).shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    if let Some(context) = context {
        chat.set_context(context);
    }
    let (conversation, _) = talk(chat);
    let ran = Arc::new(Mutex::new(Vec::new()));
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: ran.clone(),
        held: None,
        files,
    });
    let actions = Arc::new(Mutex::new(Actions::new(policy, places, effects)));
    let rules = Arc::new(Mutex::new(Vec::new()));
    let saved = rules.clone();
    let save_rule: SaveRule = Box::new(move |rule: &Rule| saved.lock().unwrap().push(rule.text()));
    let log = FileLog::default();
    let conversation = conversation
        .with_actions(actions, save_rule)
        .with_files(Box::new(MemoryFiles(log.clone())));
    let mut shell = shell(boot, conversation);
    shell.enter("/login anthropic");
    shell.transcript.clear();
    let record = ToolRecord {
        provider,
        ran,
        rules,
    };
    (shell, record, log)
}

/// The last rows of the screen, as many as `rows` has, and nothing but blank rows between them
/// and the header.
fn assert_panel(shell: &Shell, rows: &[String]) {
    let screen = shell.screen();
    let top = HEIGHT - rows.len();
    assert_eq!(screen[top..], *rows, "{screen:#?}");
    assert_eq!(screen[top - 1], "", "{screen:#?}");
}

fn strings(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| (*row).to_owned()).collect()
}

/// A list tab's rows: its description, the search row, the items with the marker on `focus`,
/// and `footer`.
fn list_tab(
    description: &str,
    search: &str,
    items: &[&str],
    focus: usize,
    footer: &str,
) -> Vec<String> {
    let mut rows = vec![
        overline(),
        TABS.to_owned(),
        String::new(),
        format!("  {description}"),
        String::new(),
        format!("  ⌕ {search}"),
        String::new(),
    ];
    for (index, item) in items.iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!("  {marker} {item}"));
    }
    rows.extend([String::new(), footer.to_owned()]);
    rows
}

const ALLOW: &str = "Ryuzi won't ask before using allowed tools.";
const ASK: &str = "Ryuzi will always ask for confirmation before using these tools.";
const DENY: &str = "Ryuzi will always reject requests to use denied tools.";
const WORKSPACE: &str =
    "Ryuzi can read files in the workspace, and make edits when auto-accept edits is on.";

fn workspace_tab(extra: &[&str], focus: Option<usize>, footer: &str) -> Vec<String> {
    let mut rows = strings(&[
        "",
        TABS,
        "",
        &format!("  {WORKSPACE}"),
        "",
        r"  Started in:  D:\p\ws",
        "",
    ]);
    rows[0] = overline();
    let items = std::iter::once("Add directory…").chain(extra.iter().copied());
    for (index, item) in items.enumerate() {
        let marker = if focus.unwrap_or(0) == index {
            '❯'
        } else {
            ' '
        };
        rows.push(format!("  {marker} {item}"));
    }
    rows.extend([String::new(), footer.to_owned()]);
    rows
}

fn typed(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

/// permissions-panel-120x40's allowTab: the panel opens on Allow with every source's rules sorted
/// by text and the active tab in inverse video; without auto mode the tab row has no Auto mode tab
/// and Allow reads the comparator's description for that state. Esc closes it with no transcript
/// line and sends nothing.
#[test]
fn the_permissions_panel_opens_on_allow_with_the_sorted_rules_and_no_auto_mode_tab() {
    let mut boot = Boot::default();
    let (mut shell, record, log) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    let items = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    let allow = list_tab(ALLOW, "type to search", &items, 0, SEARCH_FOOTER);
    assert_eq!(allow.len(), 14, "rows 26 to 39");
    assert_panel(&shell, &allow);
    let tab: Vec<(usize, usize)> = (33..40).map(|column| (27, column)).collect();
    assert_eq!(shell.inverse(), tab, "' Allow ' in inverse video");
    shell.key(Key::Esc);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert!(shell.transcript.is_empty(), "{:?}", shell.transcript);
    assert_eq!(shell.screen()[37], "❯\u{a0}");
    assert!(record.provider.requests().is_empty());
    assert!(log.lock().unwrap().is_empty());
}

/// Tab and Right go to the next tab, Left to the previous one, and both wrap: Ask, Deny (no
/// PowerShell entry, which needs a PowerShell tool), Workspace, Recently blocked, Allow.
#[test]
fn the_permissions_tabs_cycle_and_wrap() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Tab);
    let ask = [
        "Add a new rule…",
        "Bash(echo local-ask)",
        "Bash(echo project-ask)",
        "Bash(echo user-ask)",
    ];
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 0, SEARCH_FOOTER),
    );
    let tab: Vec<(usize, usize)> = (41..46).map(|column| (28, column)).collect();
    assert_eq!(shell.inverse(), tab, "' Ask '");
    shell.key(Key::Right);
    let deny = [
        "Add a new rule…",
        "Bash(echo cli-deny)",
        "Bash(echo local-deny)",
        "Bash(echo project-deny)",
        "Bash(echo user-deny)",
    ];
    assert_panel(
        &shell,
        &list_tab(DENY, "type to search", &deny, 0, SEARCH_FOOTER),
    );
    shell.key(Key::Right);
    let footer = "  ↓ to navigate · ←/→ to switch · Esc to close";
    assert_panel(&shell, &workspace_tab(&[], None, footer));
    shell.key(Key::Right);
    let recent = strings(&[
        "",
        TABS,
        "",
        "  No recent blocks. Commands auto mode blocks will appear here.",
        "",
        "  ←/→ to switch · Esc to close",
    ]);
    let recent = [vec![overline()], recent[1..].to_vec()].concat();
    assert_panel(&shell, &recent);
    let tab: Vec<(usize, usize)> = (14..32).map(|column| (35, column)).collect();
    assert_eq!(shell.inverse(), tab, "' Recently blocked '");
    shell.key(Key::Right);
    assert_eq!(shell.screen()[29], format!("  {ALLOW}"));
    shell.key(Key::Left);
    assert_panel(&shell, &recent);
    shell.key(Key::Left);
    assert_panel(&shell, &workspace_tab(&[], None, footer));
}

/// add-ask-user and add-allow: Down focuses the list, Enter on 'Add a new rule…' opens the form,
/// a valid rule asks where to save it, and Enter saves it there and in the Session's rules at
/// once: the list shows it in its sorted place with focus on 'Add a new rule…', and a call it
/// allows runs without asking. Closing the panel leaves the command and one row per change.
#[test]
fn a_rule_added_in_the_panel_is_saved_where_chosen_and_applies_at_once() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("toolu_p27_000001", "echo added", "Print a word")],
        text("Done."),
    ];
    let (mut shell, record, log) = panel_shell(&mut boot, turns, seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Down);
    let items = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, LIST_FOOTER),
    );
    shell.key(Key::Enter);
    let form = |input: &str| {
        let mut rows = strings(&[
            "",
            "  Add allow permission rule",
            "",
            "  Permission rules are a tool name, optionally followed by a specifier in parentheses.",
            "",
            "  Rule",
            format!("  > {input}").trim_end(),
            "  e.g., WebFetch or Bash(ls *)",
            "",
            "  Enter to continue · Esc to cancel",
        ]);
        rows[0] = overline();
        rows
    };
    assert_panel(&shell, &form(""));
    typed(&mut shell, "Bash(echo added)");
    assert_panel(&shell, &form("Bash(echo added)"));
    shell.key(Key::Enter);
    let destination = |focus: usize| {
        let mut rows = strings(&[
            "",
            "  Add allow permission rule",
            "",
            "    Bash(echo added)",
            "    The Bash command echo added",
            "",
            "  Where should this rule be saved?",
        ]);
        rows[0] = overline();
        let choices = [
            r"1. Project settings (local)  Saved in .ryuzi\settings.local.json",
            r"2. Project settings          Checked in at .ryuzi\settings.json",
            "3. User settings             Saved in ~/.ryuzi/settings.json",
        ];
        for (index, choice) in choices.iter().enumerate() {
            let marker = if index == focus { '❯' } else { ' ' };
            rows.push(format!("  {marker} {choice}"));
        }
        rows.extend([
            String::new(),
            "  ↑/↓ to navigate · Enter to select · Esc to cancel".to_owned(),
        ]);
        rows
    };
    assert_panel(&shell, &destination(0));
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert_panel(&shell, &destination(2));
    shell.key(Key::Enter);
    assert_eq!(*log.lock().unwrap(), ["add User allow Bash(echo added)"]);
    let items = [
        "Add a new rule…",
        "Bash(echo added)",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, LIST_FOOTER),
    );
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [result("/permissions", "Added allow rule Bash(echo added)")]
    );
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ /permissions");
    assert_eq!(screen[7], "  ⎿ \u{a0}Added allow rule Bash(echo added)");
    assert!(
        record.provider.requests().is_empty(),
        "the panel sends nothing"
    );

    shell.prompt("Print it.");
    assert_eq!(record.ran(), ["echo added"], "the new rule allows it");
}

/// add-invalid: an unclosed parenthesis is refused under the field and nothing is saved; Esc
/// returns to the list with the list focused.
#[test]
fn a_malformed_rule_is_refused_and_esc_returns_to_the_list() {
    let mut boot = Boot::default();
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    typed(&mut shell, "Bash(");
    shell.key(Key::Enter);
    let mut rows = strings(&[
        "",
        "  Add allow permission rule",
        "",
        "  Permission rules are a tool name, optionally followed by a specifier in parentheses.",
        "",
        "  Rule",
        "  > Bash(",
        "  ✘ Malformed Tool(content) rule.",
        "    Rules take the form Tool or Tool(content) and must end at the closing \")\"; parentheses inside the content are",
        "    literal",
        "",
        "  Enter to continue · Esc to cancel",
    ]);
    rows[0] = overline();
    assert_panel(&shell, &rows);
    shell.key(Key::Esc);
    let items = [
        "Add a new rule…",
        "Bash(echo cli-allow)",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &items, 0, LIST_FOOTER),
    );
    assert!(log.lock().unwrap().is_empty());
    shell.key(Key::Esc);
    assert!(shell.transcript.is_empty());
}

/// delete-project-ask and the command-line rule: Enter on a rule asks with its source, focus on
/// 'No, cancel'; Yes removes it from its file, or from the Session alone for a command-line rule,
/// and focus moves to the rule now in its place; Esc in the dialog returns to 'Add a new rule…'.
#[test]
fn a_rule_deleted_in_the_panel_leaves_its_file_and_the_session() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call(
            "toolu_p27_000002",
            "echo cli-allow",
            "Print a word",
        )],
        text("Done."),
    ];
    let (mut shell, record, log) = panel_shell(&mut boot, turns, seeded(), Vec::new(), None);
    shell.enter("/permissions");
    shell.key(Key::Right);
    for _ in 0..3 {
        shell.key(Key::Down);
    }
    let ask = [
        "Add a new rule…",
        "Bash(echo local-ask)",
        "Bash(echo project-ask)",
        "Bash(echo user-ask)",
    ];
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 2, LIST_FOOTER),
    );
    shell.key(Key::Enter);
    let dialog = |kind: &str, rule: &str, command: &str, source: &str, yes: bool| {
        let marker = |on: bool| if on { '❯' } else { ' ' };
        let mut rows = strings(&[
            "",
            &format!("  Delete {kind} rule?"),
            "",
            &format!("    {rule}"),
            &format!("    The Bash command {command}"),
            &format!("    {source}"),
            "",
            "  Ryuzi stops applying this rule.",
            "",
            &format!("  {} Yes, delete", marker(yes)),
            &format!("  {} No, cancel", marker(!yes)),
            "",
            "  Enter to confirm · Esc to cancel",
        ]);
        rows[0] = overline();
        rows
    };
    let project = |yes| {
        dialog(
            "ask",
            "Bash(echo project-ask)",
            "echo project-ask",
            "From shared project settings",
            yes,
        )
    };
    assert_panel(&shell, &project(false));
    shell.key(Key::Up);
    assert_panel(&shell, &project(true));
    shell.key(Key::Enter);
    assert_eq!(
        *log.lock().unwrap(),
        ["delete Project ask Bash(echo project-ask)"]
    );
    let ask = [
        "Add a new rule…",
        "Bash(echo local-ask)",
        "Bash(echo user-ask)",
    ];
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 2, LIST_FOOTER),
    );
    // Esc in the dialog returns focus to 'Add a new rule…'.
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    assert_panel(
        &shell,
        &list_tab(ASK, "type to search", &ask, 0, LIST_FOOTER),
    );

    shell.key(Key::Left);
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let cli = |yes| {
        dialog(
            "allow",
            "Bash(echo cli-allow)",
            "echo cli-allow",
            "From CLI argument",
            yes,
        )
    };
    assert_panel(&shell, &cli(false));
    shell.key(Key::Up);
    shell.key(Key::Enter);
    assert_eq!(
        log.lock().unwrap().len(),
        1,
        "a command-line rule is in no file"
    );
    let allow = [
        "Add a new rule…",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &allow, 1, LIST_FOOTER),
    );
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [Entry::Submitted {
            line: "/permissions".into(),
            result: vec![
                "Deleted ask rule Bash(echo project-ask)".into(),
                "Deleted allow rule Bash(echo cli-allow)".into(),
            ],
        }]
    );

    shell.enter("Print it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert!(
        record.ran().is_empty(),
        "the deleted rule no longer allows it"
    );
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
}

/// search: typing filters the tab's rules without 'Add a new rule…'; Esc with text clears it and
/// keeps the focused rule; the first Down focuses the list, '/' returns to the field, Down from
/// the field focuses the first result, and Esc in the list closes the panel with no transcript
/// line.
#[test]
fn the_panel_search_filters_clears_and_returns() {
    let mut boot = Boot::default();
    let launch_free = (Launch::default(), seeded().1);
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), launch_free, Vec::new(), None);
    shell.enter("/permissions");
    let all = [
        "Add a new rule…",
        "Bash(echo local-allow)",
        "Bash(echo project-allow)",
        "Bash(echo user-allow)",
    ];
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &all, 0, SEARCH_FOOTER),
    );
    typed(&mut shell, "project");
    let clear = "  ↓ to navigate · Esc to clear";
    assert_panel(
        &shell,
        &list_tab(ALLOW, "project", &["Bash(echo project-allow)"], 0, clear),
    );
    shell.key(Key::Esc);
    let back = "  ↓ to navigate · Esc to go back";
    assert_panel(&shell, &list_tab(ALLOW, "type to search", &all, 2, back));
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert_panel(
        &shell,
        &list_tab(ALLOW, "type to search", &all, 3, LIST_FOOTER),
    );
    shell.key(Key::Char('/'));
    assert_panel(&shell, &list_tab(ALLOW, "type to search", &all, 3, back));
    typed(&mut shell, "local");
    let local = ["Bash(echo local-allow)"];
    assert_panel(&shell, &list_tab(ALLOW, "local", &local, 0, clear));
    shell.key(Key::Down);
    let found = "  ←/→ to switch · / to search · Enter to select · Esc to close";
    assert_panel(&shell, &list_tab(ALLOW, "local", &local, 0, found));
    shell.key(Key::Esc);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert!(shell.transcript.is_empty());
}

/// Evidence 2536c73b-9e09-4414-b880-6b397057026d: a search no rule matches says so above 'Esc to
/// clear'; the search field draws its cursor cell after the typed text while it takes text, and
/// the rule form after its input, also once the rule is refused.
#[test]
fn a_search_without_a_match_says_so_and_the_fields_draw_their_cursor() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), seeded(), Vec::new(), None);
    shell.enter("/permissions");
    let tab =
        |row: usize| -> Vec<(usize, usize)> { (33..40).map(|column| (row, column)).collect() };
    assert_eq!(
        shell.inverse(),
        tab(27),
        "no cursor before the field takes text"
    );
    typed(&mut shell, "zz");
    let mut rows = list_tab(ALLOW, "zz", &[], 0, "  Esc to clear");
    rows.insert(7, "  No rules match \"zz\"".to_owned());
    assert_panel(&shell, &rows);
    let mut cells = tab(31);
    cells.push((35, 6));
    assert_eq!(shell.inverse(), cells);
    shell.key(Key::Esc);
    let mut cells = tab(27);
    cells.push((31, 4));
    assert_eq!(shell.inverse(), cells, "the cleared field still takes text");
    shell.key(Key::Esc);
    shell.key(Key::Enter);
    typed(&mut shell, "Bash(x");
    assert_eq!(shell.inverse(), [(36, 10)]);
    shell.key(Key::Enter);
    assert_eq!(shell.inverse(), [(34, 10)]);
}

/// workspace-add-remove: 'Add directory…' takes a path, the trust question asks about the folder,
/// and Yes adds it for the Session only; Enter on it asks to remove it, and Yes removes it again.
/// No file changes, and the transcript holds a row for each change.
#[test]
fn the_workspace_tab_adds_and_removes_a_folder_for_the_session() {
    let mut boot = Boot::default();
    let files = vec![(PathBuf::from(r"D:\p\extraA\a.txt"), b"alpha\n".to_vec())];
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), seeded(), files, None);
    shell.enter("/permissions");
    for _ in 0..3 {
        shell.key(Key::Right);
    }
    shell.key(Key::Down);
    let focused = "  ←/→ to switch · Enter to select · Esc to close";
    assert_panel(&shell, &workspace_tab(&[], Some(0), focused));
    shell.key(Key::Enter);
    let form = |input: &str| {
        let mut rows = strings(&[
            "",
            "  Add directory to workspace",
            "",
            "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on.",
            "",
            "  Directory path",
            &format!("  > {input}"),
            "",
            "  Enter to add · Esc to cancel",
        ]);
        rows[0] = overline();
        rows
    };
    assert_panel(&shell, &form("../other-project"));
    typed(&mut shell, r"D:\p\extraA");
    assert_panel(&shell, &form(r"D:\p\extraA"));
    shell.key(Key::Enter);
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 0));
    shell.key(Key::Down);
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 1));
    shell.key(Key::Enter);
    let list = "  ↑/↓ to navigate · ←/→ to switch · Enter to select · Esc to close";
    assert_panel(&shell, &workspace_tab(&[r"D:\p\extraA"], Some(0), list));
    assert_eq!(
        shell.conversation.places().unwrap().working,
        [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraA")]
    );
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let mut remove = strings(&[
        "",
        "  Remove directory from workspace?",
        "",
        r"    D:\p\extraA",
        "",
        "  Ryuzi will no longer have access to files in this directory.",
        "",
        "    Yes, remove",
        "  ❯ No, cancel",
        "",
        "  Enter to confirm · Esc to cancel",
    ]);
    remove[0] = overline();
    assert_panel(&shell, &remove);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    assert_panel(&shell, &workspace_tab(&[], Some(0), focused));
    assert_eq!(
        shell.conversation.places().unwrap().working,
        [PathBuf::from(r"D:\p\ws")]
    );
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [Entry::Submitted {
            line: "/permissions".into(),
            result: vec![
                r"Added directory D:\p\extraA to workspace for this session".into(),
                r"Removed directory D:\p\extraA from workspace".into(),
            ],
        }]
    );
    assert!(log.lock().unwrap().is_empty(), "no file changes");
}

/// The add-directory trust question in the panel's layout, `focus` 0 on 'No, leave it out'.
fn trust_question(folder: &str, focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    let mut rows = vec![
        overline(),
        "   Adding a new directory:".to_owned(),
        String::new(),
        format!("   {folder}"),
        String::new(),
        "   This session hasn't worked here before. Is this a directory you created or one you trust?"
            .to_owned(),
    ];
    let paragraph =
        "Ryuzi'll be able to read, edit, and execute files here. Its skills, commands, and \
                     agents load and can run commands, and so can the git settings of its \
                     repository. Your answer holds for this session. Starting Ryuzi in this \
                     directory and trusting it there lasts, and covers its whole repository or \
                     everything below it.";
    rows.extend(
        wrap::words(paragraph, WIDTH - 6)
            .into_iter()
            .map(|row| format!("   {row}")),
    );
    rows.extend([
        String::new(),
        "   Security guide".to_owned(),
        String::new(),
        format!("   {} No, leave it out", marker(0)),
        format!("   {} Yes, add it", marker(1)),
        String::new(),
        "   Enter to confirm · Esc to cancel".to_owned(),
    ]);
    rows
}

/// The /add-dir dialog after the trust question, `focus` on a choice from 0.
fn add_dir_dialog(folder: &str, focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    let mut rows = vec![
        overline(),
        "  Add directory to workspace".to_owned(),
        String::new(),
        format!("  {folder}"),
        String::new(),
        "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on."
            .to_owned(),
        String::new(),
    ];
    let choices = [
        "Yes, for this session",
        "Yes, and remember this directory",
        "No",
    ];
    for (index, choice) in choices.iter().enumerate() {
        rows.push(format!("  {} {}. {choice}", marker(index), index + 1));
    }
    rows.extend([
        String::new(),
        "  Enter to confirm · Esc to cancel".to_owned(),
    ]);
    rows
}

fn extra_files() -> Vec<(PathBuf, Vec<u8>)> {
    vec![
        (PathBuf::from(r"D:\p\extraA\a.txt"), b"alpha\n".to_vec()),
        (PathBuf::from(r"D:\p\extraB\b.txt"), b"beta\n".to_vec()),
        (PathBuf::from(r"D:\p\afile.txt"), b"file\n".to_vec()),
    ]
}

/// session-accept-edits' dialog steps: the trust question, then the three choices; choice 1 adds
/// the folder to the Session's working directories and saves nothing.
#[test]
fn add_dir_asks_trust_then_adds_the_folder_for_the_session() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, record, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter(r"/add-dir D:\p\extraA");
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 0));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert_panel(&shell, &add_dir_dialog(r"D:\p\extraA", 0));
    shell.key(Key::Enter);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(
        shell.transcript,
        [result(
            r"/add-dir D:\p\extraA",
            r"Added D:\p\extraA as a working directory for this session · /permissions to manage"
        )]
    );
    assert_eq!(
        shell.conversation.places().unwrap().working,
        [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraA")]
    );
    assert!(log.lock().unwrap().is_empty());
    assert!(record.provider.requests().is_empty());
}

/// remember-accept-edits: choice 2 also saves the folder in the local settings file.
#[test]
fn add_dir_remembers_the_folder_in_the_local_settings() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Down);
    assert_panel(&shell, &add_dir_dialog(r"D:\p\extraA", 1));
    shell.key(Key::Enter);
    assert_eq!(*log.lock().unwrap(), [r"remember D:\p\extraA"]);
    assert_eq!(
        shell.transcript,
        [result(
            r"/add-dir D:\p\extraA",
            r"Added D:\p\extraA as a working directory and saved to local settings · /permissions to manage"
        )]
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
}

/// errors: a missing path, a file and the working directory each leave one row and change
/// nothing.
#[test]
fn add_dir_refuses_a_missing_path_a_file_and_the_working_directory() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter(r"/add-dir D:\p\missing");
    shell.enter(r"/add-dir D:\p\afile.txt");
    shell.enter(r"/add-dir D:\p\ws");
    assert_eq!(
        shell.transcript,
        [
            result(
                r"/add-dir D:\p\missing",
                r"Path D:\p\missing was not found."
            ),
            result(
                r"/add-dir D:\p\afile.txt",
                r"D:\p\afile.txt is not a directory. Did you mean to add the parent directory D:\p?"
            ),
            result(
                r"/add-dir D:\p\ws",
                r"D:\p\ws is already the current working directory."
            ),
        ]
    );
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    assert!(log.lock().unwrap().is_empty());
}

/// dialog-no and the declined trust question: choice 3, Esc at the dialog and No at the trust
/// question each leave 'Did not add …' and add nothing.
#[test]
fn add_dir_declined_or_cancelled_adds_nothing() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, log) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    let declined = result(
        r"/add-dir D:\p\extraA",
        r"Did not add D:\p\extraA as a working directory.",
    );
    // No, leave it out.
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Enter);
    // 3. No.
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert_panel(&shell, &add_dir_dialog(r"D:\p\extraA", 2));
    shell.key(Key::Enter);
    // Esc at the dialog.
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [declined.clone(), declined.clone(), declined]
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    assert!(log.lock().unwrap().is_empty());
}

/// noArgumentForm, noArgumentEsc and noarg-typed: bare /add-dir opens the path form; Esc leaves
/// 'Did not add a working directory.'; a typed path goes to the trust question and Yes adds it for
/// the Session without the three choices.
#[test]
fn bare_add_dir_takes_a_path_or_esc() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, _) = panel_shell(&mut boot, Vec::new(), none, extra_files(), None);
    shell.enter("/add-dir");
    let mut form = strings(&[
        "",
        "  Add directory to workspace",
        "",
        "  Ryuzi will be able to read files in this directory and make edits when auto-accept edits is on.",
        "",
        "  Directory path",
        "  > ../other-project",
        "",
        "  Enter to add · Esc to cancel",
    ]);
    form[0] = overline();
    assert_panel(&shell, &form);
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript,
        [result("/add-dir", "Did not add a working directory.")]
    );
    shell.enter("/add-dir");
    typed(&mut shell, r"D:\p\extraA");
    shell.key(Key::Enter);
    assert_panel(&shell, &trust_question(r"D:\p\extraA", 0));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(
        shell.transcript[1],
        result(
            "/add-dir",
            r"Added D:\p\extraA as a working directory for this session · /permissions to manage"
        )
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
}

/// Evidence 1584c57c-c06a-4cd3-a62a-4ed1bdb9b278: before the Session's first request the
/// environment message lists the added folder; after one, the next request carries the
/// environment update after its prompt (ADR 0048), and the one after it keeps it there.
#[test]
fn an_added_folder_is_announced_to_the_next_request() {
    let mut boot = Boot::default();
    let none = (Launch::default(), Vec::new());
    let environment = Environment {
        working: PathBuf::from(r"D:\p\ws"),
        repository: false,
        additional: Vec::new(),
        platform: "win32".into(),
    };
    let context = Context {
        environment: Some(environment_text(&environment)),
        ..Context::default()
    };
    let turns = vec![text("One."), text("Two."), text("Three.")];
    let (mut shell, record, _) = panel_shell(&mut boot, turns, none, extra_files(), Some(context));
    let add = |shell: &mut Shell, folder: &str| {
        shell.enter(&format!("/add-dir {folder}"));
        shell.key(Key::Down);
        shell.key(Key::Enter);
        shell.key(Key::Enter);
    };
    add(&mut shell, r"D:\p\extraA");
    shell.prompt("Hi");
    add(&mut shell, r"D:\p\extraB");
    shell.prompt("Again");
    shell.prompt("Once more");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 3);
    let listed = Environment {
        additional: vec![PathBuf::from(r"D:\p\extraA")],
        ..environment
    };
    assert_eq!(
        requests[0].context.environment.as_deref(),
        Some(environment_text(&listed).as_str())
    );
    assert_eq!(requests[0].messages, [user("Hi")]);
    let update = Message::System(
        "# Environment update\n - Additional working directories added:\n  - D:\\p\\extraB".into(),
    );
    assert_eq!(requests[1].messages[2..], [user("Again"), update.clone()]);
    assert_eq!(
        requests[2].messages[2..],
        [user("Again"), update, assistant("Two."), user("Once more")]
    );
    assert_eq!(
        requests[2].context.environment, requests[0].context.environment,
        "the first environment message stays as it was sent"
    );
}

/// settings-key-order-and-detailed-view-120x40's detailed-ctrlc-draft and detailed-ctrlc-empty:
/// Ctrl+C leaves the detailed view and keeps the draft, and a second Ctrl+C clears it.
#[test]
fn ctrl_c_leaves_the_detailed_view_and_keeps_the_draft() {
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    typed(&mut shell, "c09 draft");
    let normal = shell.screen();
    shell.key(Key::CtrlO);
    assert_eq!(shell.screen()[39], view::DETAILED_FOOTER);
    assert!(shell.key(Key::CtrlC).is_empty(), "the session stays open");
    assert_eq!(shell.screen(), normal);
    assert_eq!(shell.composer.draft().text(), "c09 draft");
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.composer.draft().text(), "");
}

/// detailed-ctrld and detailed-paste: Ctrl+D, once or twice, and a paste leave the detailed view
/// as it is, and Ctrl+O returns to an empty composer.
#[test]
fn ctrl_d_and_a_paste_leave_the_detailed_view_unchanged() {
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    let normal = shell.screen();
    shell.key(Key::CtrlO);
    let detailed = shell.screen();
    assert!(shell.key(Key::CtrlD).is_empty());
    assert!(shell.key(Key::CtrlD).is_empty());
    let paste = Input::Paste("c09 pasted text".into());
    assert!(shell.input(paste, Instant::now(), WIDTH, HEIGHT).is_empty());
    assert_eq!(shell.screen(), detailed);
    shell.key(Key::CtrlO);
    assert_eq!(shell.screen(), normal);
}
