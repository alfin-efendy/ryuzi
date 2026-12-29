//! EnterWorktree and ExitWorktree in the shell and the question about the worktree at its end
//! (fixtures/background/worktree-shell-120x40.json; F12 R58), with a worktree the in-memory
//! effects make. apps/cli/tests/terminal_exit.rs runs the shell with git.
use super::super::worktree_exit::{Dialog, Parting};
use super::scheduled::{job, plant};
use super::*;
use crate::domain::worktree::leaving::{Head, Question, Seen, Standing};
use serde_json::Value;

const CASES: &str =
    include_str!("../../../../../../../tests/fixtures/background/worktree-shell-120x40.json");
const WORKSPACE: &str = r"D:\p\ws";

/// The recorded rows of step `step` of `case`, in Ryuzi's spelling, for the workspace D:\p\ws.
fn recorded(case: &str, step: &str) -> Vec<(usize, String)> {
    let cases: Value = serde_json::from_str(CASES).unwrap();
    let steps = cases["cases"][case]["steps"].as_array().unwrap().clone();
    let step = (steps.iter().find(|found| found["label"] == step)).expect("a recorded step");
    let rows = step["rows"].as_object().expect("rows of its own");
    let mut rows: Vec<_> = rows
        .iter()
        .map(|(at, row)| {
            let row = ours(row.as_str().unwrap());
            (at.parse().unwrap(), row)
        })
        .collect();
    rows.sort();
    rows
}

/// Recorded words in Ryuzi's spelling, for the workspace D:\p\ws.
fn ours(text: &str) -> String {
    text.replace(r"{run}\ws", WORKSPACE)
        .replace("{run}", r"D:\p")
        .replace(".claude", ".ryuzi")
        .replace("Claude Code", "Ryuzi")
        .replace("Claude", "Ryuzi")
}

/// The recorded rows of `step` from the one that starts with `from` to the next blank row.
fn block(case: &str, step: &str, from: &str) -> Vec<String> {
    let rows = recorded(case, step);
    let first = (rows.iter().rposition(|(_, row)| row.starts_with(from))).expect("the block");
    let start = rows[first].0;
    (rows[first..].iter().enumerate())
        .take_while(|(index, (at, _))| *at == start + index)
        .map(|(_, (_, row))| row.clone())
        .collect()
}

/// Whether `rows` follow each other on the screen.
#[track_caller]
fn assert_shown(shell: &Shell<'_>, rows: &[String]) {
    let screen = shell.screen();
    let plain = |row: &String| row.replace('\u{a0}', " ");
    let screen: Vec<_> = screen.iter().map(plain).collect();
    let rows: Vec<_> = rows.iter().map(plain).collect();
    assert!(
        screen.windows(rows.len()).any(|window| window == rows),
        "{rows:#?}\nnot on {screen:#?}"
    );
}

fn tool(id: &str, name: &str, input: Value) -> Vec<Content> {
    vec![tool_call(id, name, input)]
}

fn enter() -> Vec<Content> {
    tool(
        "enter",
        "EnterWorktree",
        serde_json::json!({"name": "c12wt"}),
    )
}

const TREE: &str = r"D:\p\ws\.ryuzi\worktrees\c12wt";
const REMOVED: &str = r"git worktree remove D:\p\ws\.ryuzi\worktrees\c12wt";

/// The interactive shell with `turns` to come, which may write files unasked.
fn worktree_shell<'a>(boot: &'a mut Boot, turns: Vec<Vec<Content>>) -> (Shell<'a>, ToolRecord) {
    shell_answered_by(boot, anthropic().turns(turns))
}

fn shell_answered_by(boot: &mut Boot, provider: Recording) -> (Shell<'_>, ToolRecord) {
    let mut policy = Policy::default();
    policy.mode = permission::Mode::AcceptEdits;
    let places = Places {
        working: vec![PathBuf::from(WORKSPACE)],
        home: None,
    };
    let provider = provider.shared();
    let (mut shell, record) =
        tool_shell_with(boot, provider, policy, None, places, Vec::new(), true);
    shell.workspace = PathBuf::from(WORKSPACE);
    (shell, record)
}

/// The cell /status shows under `cwd:`, its rows joined.
fn status_folder(shell: &mut Shell<'_>) -> String {
    shell.enter("/status");
    let screen = shell.screen();
    let at = (screen.iter().position(|row| row.starts_with("  cwd:"))).expect("the cwd row");
    let cell = |row: &String| row.chars().skip(30).collect::<String>();
    let mut folder = cell(&screen[at]);
    for row in &screen[at + 1..] {
        if !row.starts_with(&" ".repeat(30)) {
            break;
        }
        folder.push_str(&cell(row));
    }
    shell.key(Key::Esc);
    folder
}

/// worktree-shell-120x40.json, tools: the calls' rows; the next `!` command and /status in the
/// worktree, while the header stays; and the original folder after ExitWorktree. The other
/// Sessions are told the same folder (registration).
#[test]
fn both_tools_move_the_session_and_the_shell_follows() {
    let mut boot = Boot::default();
    let turns = vec![
        enter(),
        text("ENTERED-DONE"),
        text("SHELL-IN-DONE"),
        tool(
            "leave",
            "ExitWorktree",
            serde_json::json!({"action": "keep"}),
        ),
        text("LEFT-DONE"),
        text("SHELL-OUT-DONE"),
    ];
    let (mut shell, record) = worktree_shell(&mut boot, turns);
    let header = shell.screen()[..4].to_vec();
    assert!(header[3].ends_with(r"~\workspace"), "{header:?}");
    shell.prompt("Work in a worktree.");
    assert_shown(&shell, &block("tools", "enter", "● Creating worktree"));
    assert_eq!(shell.screen()[..4], header, "the header stays");

    shell.prompt("!pwd");
    assert_shown(&shell, &["! pwd".into(), format!("  ⎿  {TREE}")]);
    assert_eq!(status_folder(&mut shell), TREE);
    assert_eq!(shell.conversation.moved_folder(), Some(TREE.into()));

    shell.prompt("Leave it.");
    assert_shown(&shell, &block("tools", "leave", "● Exiting worktree"));
    shell.prompt("!pwd");
    assert_shown(&shell, &["! pwd".into(), format!("  ⎿  {WORKSPACE}")]);
    assert_eq!(status_folder(&mut shell), WORKSPACE);
    assert_eq!(shell.conversation.moved_folder(), Some(WORKSPACE.into()));
    assert_eq!(record.ran(), ["pwd", "pwd"]);
}

/// mention-one: the files a prompt names with `@` are read in the folder the Session works in.
#[test]
fn a_mention_is_read_where_the_session_works() {
    let keep = serde_json::json!({"action": "keep"});
    let turns = vec![
        text("LOOK-DONE"),
        enter(),
        text("ENTERED-DONE"),
        text("LOOK-DONE"),
        tool("leave", "ExitWorktree", keep),
        text("LEFT-DONE"),
        text("LOOK-DONE"),
    ];
    let mut boot = Boot::default();
    let (mut shell, _) = worktree_shell(&mut boot, turns);
    let folders = Arc::new(Mutex::new(Vec::new()));
    let read = folders.clone();
    let attach = move |prompt: &str, folder: &Path| {
        if prompt.contains('@') {
            read.lock().unwrap().push(folder.to_path_buf());
        }
        Default::default()
    };
    shell.conversation = shell.conversation.with_attach(Box::new(attach));
    let look = "Look at @README.md now.";
    for prompt in [look, "Enter.", look, "Leave.", look] {
        shell.prompt(prompt);
    }
    let read = [WORKSPACE, TREE, WORKSPACE].map(PathBuf::from);
    assert_eq!(*folders.lock().unwrap(), read);
}

/// The other rows of both tools: a removal, and the refusals, whose words after the first
/// sentence are those the Model gets (rows, clean).
#[test]
fn a_removal_and_the_refusals_have_the_recorded_rows() {
    let mut boot = Boot::default();
    let remove = |id: &str| tool(id, "ExitWorktree", serde_json::json!({"action": "remove"}));
    let turns = vec![
        tool(
            "none",
            "ExitWorktree",
            serde_json::json!({"action": "keep"}),
        ),
        enter(),
        tool(
            "second",
            "EnterWorktree",
            serde_json::json!({"name": "second"}),
        ),
        remove("clean"),
        text("CLEAN-DONE"),
    ];
    let (mut shell, record) = worktree_shell(&mut boot, turns);
    shell.prompt("Try the worktree tools.");
    assert_shown(&shell, &block("rows", "clean", "● Cleaning up worktree"));
    let screen = shell.screen();
    for (call, starts) in [
        (
            "● Exiting worktree",
            "  ⎿  Error: No-op: there is no active EnterWorktree session to exit.",
        ),
        (
            "● Creating worktree(second)",
            "  ⎿  Error: Already in a worktree session.",
        ),
    ] {
        let at = (screen.iter().position(|row| row == call)).unwrap_or_else(|| panic!("{call}"));
        let below = screen[at + 1].replace('\u{a0}', " ");
        assert!(below.starts_with(starts), "{below}");
    }
    assert_eq!(record.ran(), [REMOVED]);
}

/// The permission question of a removal that discards work, its Yes and its Escape (rows, ask and
/// discarded; discard-no). The recorded second choice does nothing there and is left out.
#[test]
fn a_removal_that_discards_work_asks_in_the_recorded_card() {
    let mut rows = block("rows", "ask", "─");
    let second = (rows.iter().position(|row| row.starts_with("   2. "))).unwrap();
    rows.remove(second);
    rows[second] = rows[second].replace("3. No", "2. No");
    for yes in [true, false] {
        let mut boot = Boot::default();
        let turns = vec![
            enter(),
            vec![write_call(
                "dirty",
                r"D:\p\ws\.ryuzi\worktrees\c12wt\dirty.txt",
                "dirty\n",
            )],
            tool(
                "discard",
                "ExitWorktree",
                serde_json::json!({"action": "remove", "discard_changes": true}),
            ),
            text("DISCARD-DONE"),
        ];
        let (mut shell, record) = worktree_shell(&mut boot, turns);
        shell.enter("Discard the work.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
        assert_shown(&shell, &rows);
        assert_shown(&shell, &["● Cleaning up worktree".into(), String::new()]);
        assert_shown(&shell, &block("dirty-keep", "work", "● Write"));
        shell.key(if yes { Key::Enter } else { Key::Esc });
        shell.wait(|shell| !shell.conversation.busy());
        if yes {
            assert_shown(
                &shell,
                &block("rows", "discarded", "● Cleaning up worktree"),
            );
            assert_eq!(record.ran(), [REMOVED]);
        } else {
            assert_shown(&shell, &block("discard-no", "no", "● Cleaning up worktree"));
            assert!(record.ran().is_empty());
        }
    }
}

/// The permission question of a `path` outside `.ryuzi/worktrees`, and the move after its Yes
/// (path-registered).
#[test]
fn a_path_outside_the_managed_folder_asks_in_the_recorded_card() {
    let mut boot = Boot::default();
    let turns = vec![
        tool(
            "far",
            "EnterWorktree",
            serde_json::json!({"path": r"D:\p\far"}),
        ),
        text("FAR-DONE"),
    ];
    let (mut shell, _) = worktree_shell(&mut boot, turns);
    shell.enter("Work over there.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let call = "● Entering worktree(D:\\p\\far)".to_owned();
    assert_shown(&shell, std::slice::from_ref(&call));
    let rows = block("path-registered", "ask", "─");
    // The shorter path leaves the reason on one row.
    let reason =
        " │ permission-root relocation to \"D:\\p\\far\" — a model-supplied worktree outside \
                  .ryuzi/worktrees/";
    let at = (rows.iter().position(|row| row.contains("permission-root"))).unwrap();
    let mut expected = rows[..at].to_vec();
    expected.push(reason.to_owned());
    assert_shown(&shell, &expected);
    assert_shown(
        &shell,
        &[
            String::new(),
            " Do you want to proceed?".into(),
            " ❯ 1. Yes".into(),
            "   2. No".into(),
        ],
    );
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_shown(
        &shell,
        &block("path-registered", "entered", "● Entering worktree"),
    );
    assert_eq!(status_folder(&mut shell), r"D:\p\far");
}

/// path-registered-in, path-main and path-self: from its worktree the Session moves neither to
/// one outside the project's folder nor to the main checkout, also when the person agrees, nor to
/// where it is. The worktree stays its own, which /exit asks about. path-outside is the same from
/// the main checkout, for a folder that is no worktree. The call's rows say why.
#[test]
fn a_refused_path_leaves_the_shell_where_it_was() {
    let cases: Value = serde_json::from_str(CASES).unwrap();
    for (case, path, asks) in [
        ("path-registered-in", r"D:\p\far", true),
        ("path-main", WORKSPACE, true),
        ("path-self", TREE, false),
        ("path-outside", r"D:\p\ws\elsewhere", true),
    ] {
        let entered = case != "path-outside";
        let mut turns = vec![
            tool("path", "EnterWorktree", serde_json::json!({"path": path})),
            text("DONE"),
        ];
        if entered {
            turns.insert(0, enter());
        }
        let mut boot = Boot::default();
        let (mut shell, _) = worktree_shell(&mut boot, turns);
        shell.see_worktree = dirty;
        shell.enter("Work there.");
        let asked = |shell: &Shell<'_>| shell.conversation.panel(WIDTH).is_some();
        shell.wait(|shell| !shell.conversation.busy() || asked(shell));
        assert_eq!(asked(&shell), asks, "{case}");
        if asks {
            shell.screen();
            shell.conversation.drawn();
            shell.key(Key::Enter);
            shell.wait(|shell| !shell.conversation.busy());
        }
        let stays = if entered { TREE } else { WORKSPACE };
        assert_eq!(status_folder(&mut shell), stays, "{case}");
        let screen = shell.screen();
        let call = format!("● Entering worktree({path})");
        let at = (screen.iter().position(|row| *row == call)).expect("the call's row");
        let rows = screen[at + 1..].iter().take_while(|row| !row.is_empty());
        let rows: Vec<_> = rows.map(|row| row.replace('\u{a0}', " ")).collect();
        let rows: Vec<_> = rows.iter().map(|row| row.trim_start()).collect();
        let id = if entered {
            "toolu_w_enter2"
        } else {
            "toolu_w_enter1"
        };
        let told = &cases["cases"][case]["toolResults"][id]["content"];
        let told = ours(told.as_str().unwrap());
        assert_eq!(rows.join(" "), format!("⎿  Error: {told}"), "{case}");
        assert_eq!(exit(&mut shell).is_none(), entered, "{case}");
    }
}

const DIRTY: Standing = Standing {
    files: 1,
    folders: 0,
    commits: 0,
    head: Head::Own,
};

fn dirty(_: &worktree_rules::Session) -> Seen {
    Seen::Holds(DIRTY)
}

fn clean(_: &worktree_rules::Session) -> Seen {
    Seen::Holds(Standing { files: 0, ..DIRTY })
}

/// The shell of the cases that leave from a worktree, whose first Turn ended in it with a new
/// file, and `more` Turns to come.
fn working<'a>(boot: &'a mut Boot, more: Vec<Vec<Content>>) -> Shell<'a> {
    let path = format!(r"{TREE}\dirty.txt");
    let mut turns = vec![
        enter(),
        vec![write_call("dirty", &path, "dirty\n")],
        text("WORK-DONE"),
    ];
    turns.extend(more);
    let (mut shell, _) = worktree_shell(boot, turns);
    shell.see_worktree = dirty;
    shell.prompt("Work in a worktree.");
    shell
}

/// Types /exit, as the shell's loop takes it.
fn exit(shell: &mut Shell<'_>) -> Option<Ending> {
    let effects = shell.enter("/exit");
    assert_eq!(effects, [Effect::History("/exit".into()), Effect::Exit]);
    shell.leave(Some("/exit".into()), WIDTH)
}

/// Presses `key` on the question, which then has its answer.
#[track_caller]
fn answered(shell: &mut Shell<'_>, key: Key) -> Ending {
    assert_eq!(shell.key(key), [Effect::Exit]);
    shell.leave(None, WIDTH).expect("the ending")
}

fn parting(ending: Ending) -> Parting {
    let (session, parting) = ending.worktree.expect("the worktree");
    assert_eq!(session.path, PathBuf::from(TREE));
    assert_eq!(session.original, PathBuf::from(WORKSPACE));
    parting
}

/// The recorded question of `step`, from its rule to the footer, whose path fits on its row here.
fn question(case: &str, step: &str) -> Vec<String> {
    let rows = recorded(case, step);
    let rule = |row: &str| row.starts_with('▔') || row.starts_with('─');
    let first = rows.iter().rposition(|(_, row)| rule(row)).expect("a rule");
    let mut question: Vec<String> = Vec::new();
    let mut next = rows[first].0;
    for (at, row) in &rows[first..] {
        question.extend((next..*at).map(|_| String::new()));
        next = at + 1;
        match row.strip_prefix(&" ".repeat(24)) {
            Some(rest) => question.last_mut().unwrap().push_str(rest),
            None => question.push(row.clone()),
        }
    }
    // The break can fall inside the folder's name.
    let rows = question.into_iter();
    rows.map(|row| row.replace(".claude", ".ryuzi")).collect()
}

/// dirty-escape: /exit asks; Escape goes on with the Session and shows the command; Ctrl+C twice
/// asks again, under the other rule; the third time Enter on the choice with the focus keeps.
#[test]
fn leaving_with_work_in_the_worktree_asks_every_time() {
    let mut boot = Boot::default();
    let mut shell = working(&mut boot, vec![text("STILL-DONE")]);
    assert!(exit(&mut shell).is_none());
    let screen = shell.screen();
    let asked = question("dirty-escape", "question");
    assert_eq!(screen[HEIGHT - asked.len()..], asked);
    assert_shown(&shell, &block("dirty-escape", "question", "● Write"));
    assert!(!screen.iter().any(|row| row.starts_with("❯ /exit")));

    assert!(shell.key(Key::Esc).is_empty());
    let screen = shell.screen();
    assert!(!screen.iter().any(|row| row.contains("Exiting worktree")));
    let row = "❯ /exit".to_owned();
    assert_shown(&shell, &[String::new(), row.clone(), String::new()]);

    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_none());
    let asked = question("dirty-escape", "asked-again");
    assert_eq!(shell.screen()[HEIGHT - asked.len()..], asked);
    assert!(shell.key(Key::Esc).is_empty());
    let screen = shell.screen();
    assert_eq!(screen.iter().filter(|shown| **shown == row).count(), 1);

    shell.prompt("Still here?");
    assert_shown(&shell, &block("dirty-escape", "still", "● STILL-DONE"));
    assert!(exit(&mut shell).is_none());
    assert_eq!(parting(answered(&mut shell, Key::Enter)), Parting::Kept);
}

/// dirty-remove, and the digits, which choose wherever the focus is: Remove takes with it what
/// the question told of, and nothing else.
#[test]
fn remove_is_the_second_choice() {
    let removed = Parting::Removed {
        told: Some(DIRTY),
        asked: true,
    };
    for (keys, chosen) in [
        (&[Key::Down, Key::Enter][..], &removed),
        (&[Key::Down, Key::Up, Key::Enter], &Parting::Kept),
        (&[Key::Char('2')], &removed),
        (&[Key::Down, Key::Char('1')], &Parting::Kept),
    ] {
        let mut boot = Boot::default();
        let mut shell = working(&mut boot, Vec::new());
        assert!(exit(&mut shell).is_none());
        let (last, before) = keys.split_last().unwrap();
        for key in before {
            assert!(shell.key(*key).is_empty(), "{keys:?}");
        }
        if keys == [Key::Down, Key::Enter] {
            let asked = question("dirty-remove", "answered-1");
            assert_eq!(shell.screen()[HEIGHT - asked.len()..], asked);
        }
        let ending = answered(&mut shell, *last);
        assert_eq!(&parting(ending), chosen, "{keys:?}");
    }
}

/// Ctrl+C twice at the question ends the shell without an answer: nothing is deleted, unlocked
/// or said of the worktree (fixtures/background/worktree-resume-120x40.json, ctrlc).
#[test]
fn two_ctrl_c_at_the_question_leave_the_worktree_as_it_is() {
    let mut boot = Boot::default();
    let mut shell = working(&mut boot, Vec::new());
    assert!(exit(&mut shell).is_none());
    for key in [Key::Down, Key::CtrlC] {
        assert!(shell.key(key).is_empty(), "{key:?}");
    }
    assert_eq!(answered(&mut shell, Key::CtrlC).worktree, None);
}

/// busy-dirty: /exit asks while a Turn runs, which goes on and ends under the question.
/// busy-clean: a clean worktree goes unasked then too.
#[test]
fn a_running_turn_goes_on_under_the_question() {
    for see in [dirty, clean] {
        let path = format!(r"{TREE}\dirty.txt");
        let turns = vec![enter(), vec![write_call("dirty", &path, "dirty\n")]];
        let (provider, release) = anthropic().turns(turns).gated(&["WORK-DONE"]);
        let mut boot = Boot::default();
        let (mut shell, record) = shell_answered_by(&mut boot, provider);
        shell.see_worktree = see;
        shell.enter("Work in a worktree.");
        shell.wait(|_| record.provider.requests().len() == 3);
        let ending = exit(&mut shell);
        assert!(shell.conversation.turn_running());
        if see(&session()) == clean(&session()) {
            let gone = parting(ending.expect("no question"));
            assert!(matches!(gone, Parting::Removed { asked: false, .. }));
            continue;
        }
        assert!(ending.is_none());
        let asked = question("busy-dirty", "question");
        assert_eq!(shell.screen()[HEIGHT - asked.len()..], asked);
        // The reply's text, the end of its block and its own.
        for _ in 0..3 {
            release.send(()).unwrap();
        }
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(shell.screen()[HEIGHT - asked.len()..], asked);
        assert_shown(&shell, &block("busy-dirty", "done", "● WORK-DONE"));
        assert_eq!(parting(answered(&mut shell, Key::Enter)), Parting::Kept);
    }
}

/// background-dirty: the question of the worktree takes the place of the one about background
/// work, for a clean worktree too, which then goes unasked (clean-ctrlc).
#[test]
fn the_worktree_is_asked_about_in_place_of_background_work() {
    for see in [dirty, clean] {
        let mut boot = Boot::default();
        let call = tool(
            "bg",
            "Bash",
            serde_json::json!({"command": "sleep 90", "description": "Wait",
                "run_in_background": true}),
        );
        let turns = vec![enter(), call, text("WORK-DONE")];
        let (mut shell, _) = worktree_shell(&mut boot, turns);
        shell.see_worktree = see;
        shell.enter("Work in a worktree.");
        shell.wait(|shell| !shell.conversation.busy() || shell.conversation.panel(WIDTH).is_some());
        if shell.conversation.busy() {
            shell.key(Key::Enter);
            shell.wait(|shell| !shell.conversation.busy());
        }
        assert!(shell.key(Key::CtrlC).is_empty());
        assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
        match shell.leave(None, WIDTH) {
            None => {
                let screen = shell.screen();
                assert!(screen.contains(&"  Exiting worktree session".to_owned()));
            }
            Some(ending) => assert!(matches!(
                parting(ending),
                Parting::Removed { asked: false, .. }
            )),
        }
        assert_eq!(
            shell.conversation.worktree_exit_open(),
            see(&session()) == dirty(&session())
        );
    }
}

fn session() -> worktree_rules::Session {
    worktree_rules::Session {
        original: PathBuf::from(WORKSPACE),
        path: PathBuf::from(TREE),
        branch: Some("worktree-c12wt".into()),
        repository: PathBuf::from(WORKSPACE),
        lock: None,
        made_from: Some("base".into()),
    }
}

/// clean and named-clean: a worktree with nothing to lose is asked about only when /rename named
/// the Session.
#[test]
fn a_name_makes_the_shell_ask_about_a_clean_worktree() {
    let mut boot = Boot::default();
    let mut shell = working(&mut boot, Vec::new());
    shell.see_worktree = clean;
    let gone = parting(exit(&mut shell).expect("no question"));
    assert!(matches!(gone, Parting::Removed { asked: false, .. }));

    let mut boot = Boot::default();
    let mut shell = working(&mut boot, Vec::new());
    shell.see_worktree = clean;
    shell.conversation.session_name = Some("probe-name".into());
    assert!(exit(&mut shell).is_none());
    let asked = question("named-clean", "question");
    assert_eq!(shell.screen()[HEIGHT - asked.len()..], asked);
}

/// path-dirty: git is not asked about a worktree the Session only entered, and it stays. A
/// background Session leaves its worktree to its job, as does one that is in none.
#[test]
fn a_worktree_that_is_not_the_shells_own_stays_unasked() {
    let mut boot = Boot::default();
    let turns = vec![
        tool(
            "other",
            "EnterWorktree",
            serde_json::json!({"path": r"D:\p\far"}),
        ),
        text("WORK-DONE"),
    ];
    let (mut shell, _) = worktree_shell(&mut boot, turns);
    shell.enter("Work over there.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.screen();
    shell.conversation.drawn();
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let (entered, stays) = exit(&mut shell).unwrap().worktree.unwrap();
    assert_eq!(entered.path, PathBuf::from(r"D:\p\far"));
    assert_eq!(stays, Parting::Left);

    let mut boot = Boot::default();
    let mut shell = working(&mut boot, Vec::new());
    shell.conversation.hosted = true;
    assert!(shell.leave(None, WIDTH).unwrap().worktree.is_none());

    let mut boot = Boot::default();
    let (mut shell, _) = worktree_shell(&mut boot, Vec::new());
    assert!(exit(&mut shell).unwrap().worktree.is_none());
}

/// resume-away: a Session picked with /resume works in the folder of the launch, and the
/// worktree the one before it entered stays as it is: /exit asks nothing about it and removes
/// nothing, not even a clean one.
#[test]
fn a_picked_session_leaves_the_worktree_of_the_one_before_it() {
    for see in [clean, dirty] {
        let mut boot = Boot::default();
        let mut shell = working(&mut boot, Vec::new());
        shell.see_worktree = see;
        assert_eq!(status_folder(&mut shell), TREE);
        let scratch = Scratch::new("resume-away");
        let picked = Opened {
            id: "picked".into(),
            recorder: cleared_journal(&scratch),
            reopened: Reopened::default(),
        };
        let source = Resume::Picker("/resume".into());
        assert!(shell
            .resume_selected(source, Some(picked), |_, _| panic!("no question"))
            .unwrap());
        assert_eq!(status_folder(&mut shell), WORKSPACE);
        let ending = exit(&mut shell).expect("no question about the worktree");
        assert_eq!(ending.worktree, None);
    }
}

/// Once the Session left the worktree of `-w`, /add-dir remembers a folder in the settings of the
/// folder the shell was started in and does not make the removed one again. A Session picked with
/// /resume takes no allow rule from there while nobody trusts it, and its status line does not run.
#[test]
fn the_launch_leaves_its_worktree_with_the_session() {
    let scratch = Scratch::new("launch-leaves");
    let [ws, tree, added] = ["ws", "tree", "added"].map(|name| scratch.0.join(name));
    std::fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    let rule = r#"{"permissions":{"allow":["Bash(touch *)"]},"statusLine":{"type":"command","command":"printf X"}}"#;
    std::fs::write(ws.join(".ryuzi/settings.json"), rule).unwrap();
    std::fs::create_dir(&added).unwrap();
    let mut boot = Boot::default();
    let (mut shell, record) = worktree_shell(&mut boot, Vec::new());
    shell.workspace.clone_from(&tree);
    let files = SettingsFiles(tree.clone());
    shell.conversation = shell.conversation.with_files(Box::new(files));
    shell.status_files = Some(super::super::status_line::Files::watch(tree.clone(), || ()));
    shell.launched_into = Some(worktree_rules::Session {
        original: ws.clone(),
        path: tree.clone(),
        ..session()
    });

    shell.enter(&format!("/add-dir {}", added.display()));
    for key in [Key::Down, Key::Enter, Key::Down, Key::Enter] {
        shell.key(key);
    }
    let saved = std::fs::read_to_string(ws.join(".ryuzi/settings.local.json")).unwrap();
    assert!(saved.contains("additionalDirectories"), "{saved}");
    assert!(!tree.exists());
    let until = Instant::now() + HANGS;
    let line = loop {
        if let Some(line) = shell.status_files.as_ref().unwrap().changed() {
            break line;
        }
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(line, None);

    let picked = Opened {
        id: "picked".into(),
        recorder: cleared_journal(&scratch),
        reopened: Reopened::default(),
    };
    let source = Resume::Picker("/resume".into());
    assert!(shell
        .resume_selected(source, Some(picked), |_, _| panic!("no question"))
        .unwrap());
    let judged = record.judgement.lock().unwrap();
    assert_eq!(judged.places.root(), Some(ws.as_path()));
    assert_eq!(judged.policy.rules(permission::Kind::Allow), []);
}

/// The journal of a Session that worked in a worktree and is in none now, and the environment
/// update that its next prompt carries (cut-gone).
fn left_the_worktree() -> (Reopened, Message) {
    let told = worktree_rules::moved_in(Path::new(TREE), Path::new(WORKSPACE), true);
    let reopened = Reopened {
        history: vec![user("Work in a worktree."), Message::System(told)],
        ..Default::default()
    };
    let update = worktree_rules::moved_out(Path::new(WORKSPACE), Path::new(TREE));
    (reopened, Message::System(update))
}

/// A resumed Session's next prompt tells where it works now (cut-gone). Esc before the reply gives
/// that prompt back, and Enter sends the same request again, as it does without the update
/// (tests/fixtures/terminal/esc-before-first-event-120x40.json).
#[test]
fn a_prompt_taken_back_leaves_the_move_to_the_next_one() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().gated(&["Done"]);
    let (mut shell, record) = shell_answered_by(&mut boot, provider);
    let scratch = Scratch::new("move-taken-back");
    let (reopened, update) = left_the_worktree();
    (shell.conversation).open_journal(cleared_journal(&scratch), &reopened);
    shell.enter("Go on.");
    shell.wait(|_| record.provider.requests().len() == 1);
    shell.key(Key::Esc);
    drop(release);
    assert_eq!(shell.composer.draft().text(), "Go on.");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    let sent = [user("Go on."), update];
    assert!(requests[0].messages.ends_with(&sent), "{requests:#?}");
    assert_eq!(requests[1].messages, requests[0].messages);
}

/// The first Turn has told it, and the journal keeps that, also when its request fails or a due
/// job began it: no later prompt tells it again.
#[test]
fn a_failed_prompt_and_a_due_job_have_told_the_move() {
    for due in [false, true] {
        let mut boot = Boot::default();
        let mut provider = anthropic().turns(vec![text("Done."); 2]);
        provider.fail_prompt("First.", super::answered(400, "failed"));
        let (mut shell, record) = shell_answered_by(&mut boot, provider);
        let scratch = Scratch::new("move-told-once");
        let (reopened, update) = left_the_worktree();
        (shell.conversation).open_journal(cleared_journal(&scratch), &reopened);
        if due {
            plant(&record, job("Check.", 0.0));
        } else {
            shell.enter("First.");
        }
        shell.wait(|shell| record.provider.requests().len() == 1 && !shell.conversation.busy());
        shell.prompt("Go on.");
        let requests = record.provider.requests();
        let told = |request: &Request| {
            let told = request.messages.iter().filter(|told| **told == update);
            told.count()
        };
        assert_eq!(requests.iter().map(told).collect::<Vec<_>>(), [1, 1]);
        let journal = std::fs::read_to_string(scratch.0.join("new.jsonl")).unwrap();
        assert_eq!(journal.matches("is not a git worktree now").count(), 1);
    }
}

/// The printed command names a worktree only when `-w` takes its name (chunk-w5hzhzjk.js, static
/// reading). A changed journal can name a folder whose name says something to a command line.
#[test]
fn the_printed_command_names_no_folder_that_w_refuses() {
    let scratch = Scratch::new("hint-names");
    let named = |folder: &str| {
        let path = scratch.0.join(folder);
        std::fs::create_dir_all(&path).unwrap();
        let mut boot = Boot::default();
        let (shell, record) = worktree_shell(&mut boot, Vec::new());
        record.judgement.lock().unwrap().own_worktree = Some(path);
        shell.conversation.own_worktree()
    };
    assert_eq!(named("feat+c12").as_deref(), Some("feat/c12"));
    for folder in ["$(calc)", "a b", "-p"] {
        assert_eq!(named(folder), None, "{folder}");
    }
}

/// classic-dirty-keep: the classic renderer prints the command before it asks, under its rule.
#[test]
fn the_classic_renderer_shows_the_command_above_the_question() {
    let mut boot = Boot::default();
    let mut shell = working(&mut boot, Vec::new());
    shell.composer.set_renderer(Renderer::Classic);
    assert!(shell.leave(Some("/exit".into()), WIDTH).is_none());
    let submitted = |shell: &Shell<'_>| {
        let entries = shell.transcript.iter();
        entries
            .filter(|entry| matches!(entry, Entry::Submitted { line, .. } if line == "/exit"))
            .count()
    };
    assert_eq!(submitted(&shell), 1);
    let rows = shell.conversation.panel(WIDTH).unwrap();
    assert_eq!(rows, question("classic-dirty-keep", "question"));
    assert!(shell.key(Key::Esc).is_empty());
    assert_eq!(submitted(&shell), 1);
}

/// A path wider than its column breaks at the recorded column.
#[test]
fn the_question_breaks_a_long_path_where_the_recording_does() {
    let cases: Value = serde_json::from_str(CASES).unwrap();
    for (case, step, typed) in [
        ("dirty-keep", "question", true),
        ("dirty-escape", "asked-again", false),
        ("other-branch", "question", true),
        ("w-dirty-remove", "question", true),
    ] {
        let run = "r".repeat(cases["cases"][case]["runPathCells"].as_u64().unwrap() as usize);
        let steps = cases["cases"][case]["steps"].as_array().unwrap();
        let step = steps.iter().find(|found| found["label"] == step).unwrap();
        let rows = step["rows"].as_object().unwrap();
        let row = |at: usize| {
            rows.get(&at.to_string())
                .map_or("", |row| row.as_str().unwrap())
        };
        let first = (30..HEIGHT)
            .find(|at| row(*at).starts_with(['▔', '─']))
            .unwrap();
        let expected = (first..HEIGHT).map(|at| row(at).replace("{run}", &run));
        let expected: Vec<String> = expected.collect();
        let options = expected
            .iter()
            .position(|row| row.contains("1. Keep"))
            .unwrap();
        let about: Vec<&str> = expected[2..options - 1]
            .iter()
            .map(|row| row.trim())
            .collect();
        let does = expected
            .iter()
            .find(|row| row.contains("2. Remove"))
            .unwrap();
        let question = Question {
            about: about.join(" "),
            keep: format!(r"Stays at {run}\ws\.claude\worktrees\c12wt"),
            remove: does[24..].to_owned(),
            told: None,
        };
        let dialog = Dialog::open(question, None, typed);
        assert_eq!(dialog.rows(WIDTH), expected, "{case}");
    }
}
