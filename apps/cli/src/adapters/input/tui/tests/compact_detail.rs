//! What a compaction leaves in the detailed transcript, what the classic renderer writes for it,
//! and what follows the entry it puts among the others
//! (fixtures/context/compact-detail-edges-120x40.json).

use super::*;
use crate::domain::permission::Launch;

const ASKED: &str =
    "Condense the conversation for the next turn. Preserve decisions, constraints, \
                     completed work and open requests. Do not call tools.\nReturn a concise \
                     <summary>...</summary> section.";

fn journal_in(root: &Path) -> PathBuf {
    let id = "3b9c2f4e-8a1d-4c6b-9e7f-1a2b3c4d5e6f";
    crate::adapters::output::journal::path(root, root, id)
}

/// A shell in `root` that compacts at 100000 tokens, reads and writes there without a question
/// and opens or reopens the Session's journal.
fn small_shell<'a>(
    boot: &'a mut Boot,
    root: &Path,
    provider: Recording,
    renderer: Renderer,
) -> (Shell<'a>, ToolRecord) {
    std::fs::create_dir_all(root.join(".ryuzi")).unwrap();
    let settings = r#"{"autoCompactWindow":100000}"#;
    std::fs::write(root.join(".ryuzi/settings.json"), settings).unwrap();
    let launch = Launch {
        allow: vec![Rule::parse("Write").unwrap()],
        ..Default::default()
    };
    let places = Places {
        working: vec![root.to_path_buf()],
        home: None,
    };
    let files = ["a.txt", "b.txt", "c.txt"].map(|name| (root.join(name), b"notes\n".to_vec()));
    let policy = Policy::new(&launch, &[], true);
    let provider = provider.shared();
    let (mut shell, record) =
        tool_shell_with(boot, provider, policy, None, places, files.into(), true);
    open_in(&mut shell, &journal_in(root), renderer);
    (shell, record)
}

/// The replies of a Turn that reads the first `reads` files, one in each round, with a compaction
/// before the last of them.
fn reading(root: &Path, reads: usize) -> Recording {
    let mut turns = vec![text("One.")];
    let names = &["a.txt", "b.txt", "c.txt"][..reads];
    for (n, name) in names.iter().enumerate() {
        if n == reads - 1 {
            turns.push(text("<summary>Condensed.</summary>"));
        }
        turns.push(vec![read_call(name, root.join(name).to_str().unwrap())]);
    }
    turns.push(text("Two."));
    let mut provider = anthropic();
    provider.input_tokens = 10;
    // The reply that calls the last read but one.
    let full = if reads == 2 { "Read them." } else { "a.txt" };
    provider.prompt_tokens = [(full.to_owned(), 100_000)].into();
    provider.turns(turns)
}

/// The rows of `screen` that hold one of the calls, the summary or a group.
fn marks(screen: &[String]) -> Vec<String> {
    let mark = |row: &&String| {
        let starts = ["● Read(", "  Read ", "● Compact summary"];
        starts.iter().any(|start| row.starts_with(start)) || row.ends_with("Condensed.")
    };
    let named = |row: &String| match row.rsplit_once('\\') {
        Some((_, name)) if row.starts_with("● Read(") => format!("● Read({name}"),
        _ => row.trim_start_matches("     ").to_owned(),
    };
    screen.iter().filter(mark).map(named).collect()
}

/// The fullscreen-rounds launch: the summary stands above the last round's call, live and in the
/// reopened Session, and the short screen keeps one group.
#[test]
fn a_compaction_between_rounds_stands_above_the_last_one() {
    for reads in [2, 3] {
        let scratch = Scratch::new("compact-detail-rounds");
        let mut boot = Boot::default();
        let provider = reading(&scratch.0, reads);
        let (mut live, record) = small_shell(&mut boot, &scratch.0, provider, Renderer::Fullscreen);
        live.prompt("First.");
        live.prompt("Read them.");
        let requests = record.provider.requests();
        let compacting = requests.iter().filter(|r| r.context.compacting).count();
        assert_eq!(compacting, 1);
        let entries = live.transcript.clone();
        let mut screens = vec![live.screen()];
        live.key(Key::CtrlO);
        screens.push(live.screen());
        drop(live);

        let mut boot = Boot::default();
        let (mut again, _) = small_shell(&mut boot, &scratch.0, anthropic(), Renderer::Fullscreen);
        assert_eq!(again.transcript, entries, "{reads}");
        for detailed in [false, true] {
            let screen = again.screen();
            for screen in [&screen, &screens[usize::from(detailed)]] {
                let shown = marks(screen);
                if !detailed {
                    assert_eq!(shown, [format!("  Read {reads} files")]);
                    continue;
                }
                let mut want: Vec<String> = ["a.txt", "b.txt", "c.txt"][..reads]
                    .iter()
                    .map(|name| format!("● Read({name})"))
                    .collect();
                let summary = ["● Compact summary", "Condensed."].map(str::to_owned);
                // The last round before the compaction made the last call but one.
                want.splice(reads - 2..reads - 2, summary);
                assert_eq!(shown, want, "{screen:#?}");
            }
            again.key(Key::CtrlO);
        }
    }
}

/// Escape right after such a compaction leaves the summary above the call of the round it kept, as
/// the reopened Session has it.
#[test]
fn escape_after_a_compaction_between_rounds_leaves_its_summary() {
    let scratch = Scratch::new("compact-detail-escape");
    let mut boot = Boot::default();
    let mut provider = anthropic();
    provider.input_tokens = 10;
    provider.prompt_tokens = [("Read it.".to_owned(), 100_000)].into();
    let read = read_call("a.txt", scratch.0.join("a.txt").to_str().unwrap());
    let [summary, reply] = [ASKED, "a.txt"].map(|asked| provider.hold_prompt(asked));
    let provider = provider.turns(vec![text("One."), vec![read], vec![], vec![]]);
    let (mut shell, record) = small_shell(&mut boot, &scratch.0, provider, Renderer::Fullscreen);
    shell.prompt("First.");
    shell.enter("Read it.");
    shell.wait(|_| record.provider.requests().len() == 3);
    summary.send(text("<summary>Condensed.</summary>")).unwrap();
    shell.wait(|_| record.provider.requests().len() == 4);
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    drop(reply);
    let live = std::mem::take(&mut shell.transcript);
    drop(shell);
    let at = live.iter().position(|e| matches!(e, Entry::Summary(_)));
    assert!(
        matches!(live[at.unwrap() + 1], Entry::Group(_)),
        "{live:#?}"
    );
    let mut boot = Boot::default();
    let (again, _) = small_shell(&mut boot, &scratch.0, anthropic(), Renderer::Fullscreen);
    assert_eq!(again.transcript, live);
}

/// In the focus view a compaction between two rounds leaves the Turn one summary of its calls.
#[test]
fn the_focus_view_counts_the_calls_around_a_compaction_together() {
    let mut screens = Vec::new();
    for compact in [false, true] {
        let scratch = Scratch::new("compact-detail-focus");
        let mut boot = Boot::default();
        let write = |id: &str| {
            let path = scratch.0.join(format!("{id}.md"));
            vec![write_call(id, path.to_str().unwrap(), "new\n")]
        };
        let mut turns = vec![write("one"), write("two"), write("three"), text("Done.")];
        let mut provider = anthropic();
        provider.input_tokens = 10;
        if compact {
            turns.insert(2, text("<summary>Condensed.</summary>"));
            provider.prompt_tokens = [("one".to_owned(), 100_000)].into();
        }
        let provider = provider.turns(turns);
        let (mut shell, _) = small_shell(&mut boot, &scratch.0, provider, Renderer::Fullscreen);
        shell.enter("/focus");
        shell.prompt("Write them.");
        let summary = |entry: &Entry| matches!(entry, Entry::Summary(_));
        assert_eq!(shell.transcript.iter().any(summary), compact);
        let screen = shell.screen();
        let at = screen.iter().rposition(|row| row == "❯ Write them.");
        let end = screen.iter().rposition(|row| row == "● Done.").unwrap();
        screens.push(screen[at.unwrap()..end].to_vec());
    }
    assert!(screens[0].len() > 2, "{screens:#?}");
    assert_eq!(screens[0], screens[1]);
}

/// The summary moves the entries under it one down: what a click opened, what the pointer is on
/// and the replies a scrolled view has seen stay the same ones.
#[test]
fn a_summary_among_the_entries_moves_what_points_at_them() {
    let scratch = Scratch::new("compact-detail-moves");
    let mut boot = Boot::default();
    let mut call = text("Working.");
    call.push(read_call(
        "a.txt",
        scratch.0.join("a.txt").to_str().unwrap(),
    ));
    let mut provider = anthropic();
    provider.input_tokens = 10;
    provider.prompt_tokens = [("Read it.".to_owned(), 100_000)].into();
    let held = provider.hold_prompt(ASKED);
    let turns = vec![text(&"One.\n\n".repeat(60)), call, vec![], text("Two.")];
    let provider = provider.turns(turns);
    let (mut shell, record) = small_shell(&mut boot, &scratch.0, provider, Renderer::Fullscreen);
    shell.prompt("First.");
    shell.enter("Read it.");
    shell.wait(|_| record.provider.requests().len() == 3);
    let reply = |entry: &Entry| matches!(entry, Entry::Reply { text, .. } if text == "Working.");
    shell.wait(|shell| shell.transcript.iter().any(reply));
    let working = shell.transcript.iter().position(reply).unwrap();
    shell.expanded.click(working, Instant::now());
    shell.expanded.hover.target = Some(result_clicks::Target::Result(working));
    shell.key(Key::PageUp);
    assert!(shell.anchor.is_some());
    let pill = |shell: &Shell| {
        let screen = shell.screen();
        let row = screen.iter().find(|row| row.contains("ctrl+End"));
        // The pill stands on a row of the reply.
        let row = row.unwrap_or_else(|| panic!("{screen:#?}"));
        row.trim_start_matches("  One.").trim_start().to_owned()
    };
    assert!(!pill(&shell).contains("new message"));
    held.send(text("<summary>Condensed.</summary>")).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let at = shell.transcript.iter().position(reply).unwrap();
    assert_eq!(at, working + 1, "{:#?}", shell.transcript);
    assert_eq!(shell.expanded.opened(), [at]);
    let target = shell.expanded.hover.target;
    assert_eq!(target, Some(result_clicks::Target::Result(at)));
    assert_eq!(pill(&shell), "1 new message (ctrl+End) ↓");
}

/// The classic renderer's draws of a shell, on a screen the conversation has filled.
struct Classic {
    drawing: Drawing,
    size: (usize, usize),
}

impl Classic {
    /// How many rows the next frame sends to the scrollback.
    fn draw(&mut self, shell: &mut Shell) -> usize {
        let mut scrolled = 0;
        let size = self.size;
        let draw = |drawn: &mut usize, printed: &[String], rows: &[String]| {
            scrolled = (printed.len() + rows.len()).saturating_sub(*drawn);
            *drawn = rows.len();
            Ok(())
        };
        shell
            .draw_with(&mut self.drawing, || Ok(size), draw)
            .unwrap();
        scrolled
    }
}

fn classic_shell(boot: &mut Boot, transcript: Vec<Entry>) -> (Shell<'_>, Classic) {
    let (mut shell, _) = tool_shell(boot, vec![], Policy::default(), None);
    shell.composer.set_renderer(Renderer::Classic);
    shell.conversation.set_classic(true);
    shell.transcript = transcript;
    let mut classic = Classic {
        drawing: Drawing {
            screen: Screen::Classic(0),
            message: None,
            shown: None,
            printed: 0,
        },
        size: (WIDTH, HEIGHT),
    };
    classic.draw(&mut shell);
    (shell, classic)
}

fn submitted(line: &str) -> Entry {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![text("Ok.")], Policy::default(), None);
    shell.prompt(line);
    let sent = |entry: &&Entry| matches!(entry, Entry::Submitted { .. });
    shell.transcript.iter().find(sent).unwrap().clone()
}

/// The classic-long launch: the detailed transcript of a conversation longer than the screen adds
/// no row to the scrollback, however long that is and however often Ctrl+O and Ctrl+E are pressed.
#[test]
fn classic_detailed_transcript_of_a_long_conversation_is_not_written_again() {
    for rows in [70, 3000] {
        let mut boot = Boot::default();
        // The time over each reply makes up for the detailed footer, which is two rows shorter.
        let turn = || {
            let text = "row\n\n".repeat(rows / 2);
            let label = Some("claude-opus-5-5".to_owned());
            [submitted("Go."), Entry::Reply { text, label }]
        };
        let entries = [turn(), turn()].concat();
        let (mut shell, mut classic) = classic_shell(&mut boot, entries);
        for key in ["o", "o", "o", "e", "e", "o"] {
            shell.key(if key == "o" { Key::CtrlO } else { Key::CtrlE });
            assert_eq!(classic.draw(&mut shell), 0, "{rows} {key}");
        }
    }
}

/// The classic-again and classic-tall launches: each opening adds the rows by which the summary
/// makes the transcript longer than the frame it replaces, and closing it none.
#[test]
fn classic_compacted_transcript_adds_the_rows_of_its_summary() {
    let mut added = Vec::new();
    for replies in [35, 1500] {
        let mut boot = Boot::default();
        let entries = vec![
            Entry::Summary("line\n".repeat(30).trim_end().to_owned()),
            submitted("Go."),
            Entry::reply("row\n\n".repeat(replies)),
        ];
        let (mut shell, mut classic) = classic_shell(&mut boot, entries);
        for _ in 0..3 {
            shell.key(Key::CtrlO);
            added.push(classic.draw(&mut shell));
            shell.key(Key::CtrlO);
            assert_eq!(classic.draw(&mut shell), 0);
        }
    }
    // The label, thirty rows and a blank one, less the two rows by which the footer is shorter.
    assert_eq!(added, [30; 6]);
}

/// The classic-many launch: the detailed transcript starts at the 30th message from the end, so
/// closing it writes the rows it left out.
#[test]
fn classic_detailed_transcript_gives_back_the_messages_it_left_out() {
    let mut boot = Boot::default();
    let sent = submitted("Go.");
    let turn = || [sent.clone(), Entry::reply("Done.".into())];
    let entries = (0..17).flat_map(|_| turn()).collect();
    let (mut shell, mut classic) = classic_shell(&mut boot, entries);
    shell.key(Key::CtrlO);
    assert_eq!(classic.draw(&mut shell), 0);
    shell.key(Key::CtrlO);
    // Four messages of two rows each and the two rows by which the footer is longer, less the row
    // that said how many messages were hidden.
    assert_eq!(classic.draw(&mut shell), 9);
}

/// What starts the compactions of [`rewind_restores_the_files_of_the_picked_prompt`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Start {
    Command,
    Prompt,
    Rounds,
}

/// Each of four Turns writes a file of its own, with a compaction after the second and, with two,
/// another after the third. Whatever prompt `/rewind` picks, live or in the reopened Session, the
/// files are those that stood before it, and the conversation is the one it was sent in. A reopened
/// Session offers the prompts after its last compaction.
#[test]
fn rewind_restores_the_files_of_the_picked_prompt() {
    let prompts = ["Alpha.", "Bravo.", "Charlie.", "Delta."];
    for start in [Start::Command, Start::Prompt, Start::Rounds] {
        for compactions in [1, 2] {
            for picked in 0..prompts.len() {
                rewind_to(start, compactions, false, &prompts, picked);
                if picked > compactions {
                    rewind_to(start, compactions, true, &prompts, picked);
                }
            }
        }
    }
}

/// Opens `/rewind` and picks `line`, the last prompt or command of these words.
fn pick(shell: &mut Shell, line: &str) {
    shell.enter("/rewind");
    let marked = format!("  ❯ {line}");
    let mut left = 10;
    while !shell.screen().contains(&marked) {
        assert!(left > 0, "{line}: {:#?}", shell.screen());
        left -= 1;
        shell.key(Key::Up);
    }
    shell.key(Key::Enter);
}

/// The entries above the submitted `line`.
fn before<'a>(entries: &'a [Entry], line: &str) -> &'a [Entry] {
    let sent = |entry: &Entry| match entry {
        Entry::Submitted { line: sent, .. } | Entry::SlashPrompt { line: sent, .. } => sent == line,
        _ => false,
    };
    &entries[..entries.iter().position(sent).unwrap()]
}

/// Picking the command that asked for the summary leaves the entries above the command. Only the
/// reopened Session, which starts at the compaction, keeps the summary with them.
#[test]
fn rewind_to_the_compact_command_keeps_what_stands_above_it() {
    for reopened in [false, true] {
        let scratch = Scratch::new("compact-detail-command");
        let summary = text("<summary>Condensed.</summary>");
        let provider = anthropic().turns(vec![text("One."), text("Two."), summary, text("Three.")]);
        let (mut first, mut second) = (Boot::default(), Boot::default());
        let (mut shell, _) = small_shell(&mut first, &scratch.0, provider, Renderer::Fullscreen);
        for line in ["Alpha.", "Bravo.", "/compact", "Charlie."] {
            shell.prompt(line);
        }
        let live = shell.transcript.clone();
        if reopened {
            drop(shell);
            shell = small_shell(&mut second, &scratch.0, anthropic(), Renderer::Fullscreen).0;
            assert_eq!(shell.transcript, live);
        }
        pick(&mut shell, "/compact");
        shell.key(Key::Enter);
        let draft = shell.composer.draft();
        assert_eq!(draft.text().trim_end(), "/compact", "{reopened}");
        let mut kept = before(&live, "/compact").to_vec();
        let entries = kept.len();
        // The live Session goes back to the conversation as it was before the command.
        kept.retain(|entry| reopened || !matches!(entry, Entry::Summary(_)));
        assert_eq!(kept.len() + usize::from(!reopened), entries);
        assert_eq!(shell.transcript, kept, "{reopened}");
    }
}

fn rewind_to(start: Start, compactions: usize, reopened: bool, prompts: &[&str], picked: usize) {
    let case = format!("{start:?} {compactions} {reopened} {picked}");
    let scratch = Scratch::new("compact-detail-rewind");
    let root = &scratch.0;
    let file = |n: usize| root.join(format!("f{n}.txt"));
    let id = |n: usize| format!("write-{n}");
    let mut provider = anthropic();
    provider.input_tokens = 10;
    let mut turns = Vec::new();
    for (n, prompt) in prompts.iter().enumerate() {
        turns.push(vec![write_call(&id(n), file(n).to_str().unwrap(), "new\n")]);
        let compacts = (1..=compactions).contains(&n);
        let part = text(&format!("<summary>Part {n}.</summary>"));
        if compacts && start == Start::Rounds {
            turns.push(part.clone());
            provider.prompt_tokens.insert(prompt.to_string(), 100_000);
        }
        turns.push(text("Done."));
        if compacts && start != Start::Rounds {
            turns.push(part);
        }
        if compacts && start == Start::Prompt {
            provider.prompt_tokens.insert(id(n), 100_000);
        }
    }
    let mut boot = Boot::default();
    turns.push(text("After."));
    let provider = provider.turns(turns);
    let (mut shell, record) = small_shell(&mut boot, root, provider, Renderer::Fullscreen);
    for (n, prompt) in prompts.iter().enumerate() {
        shell.prompt(prompt);
        for (path, bytes) in record.files.lock().unwrap().iter() {
            std::fs::write(path, bytes).unwrap();
        }
        assert!(file(n).exists(), "{case}");
        if start == Start::Command && (1..=compactions).contains(&n) {
            shell.prompt("/compact");
        }
    }
    let requests = record.provider.requests();
    let compacting = requests.iter().filter(|r| r.context.compacting).count();
    assert_eq!(compacting, compactions, "{case}");
    let mut second = Boot::default();
    if reopened {
        let live = std::mem::take(&mut shell.transcript);
        drop(shell);
        let provider = anthropic().turns(vec![text("After.")]);
        shell = small_shell(&mut second, root, provider, Renderer::Fullscreen).0;
        assert_eq!(shell.transcript, live, "{case}");
    }

    let live = shell.transcript.clone();
    pick(&mut shell, prompts[picked]);
    let both = "  ❯ 1. Restore code and conversation";
    assert!(shell.screen().iter().any(|row| row == both), "{case}");
    shell.key(Key::Enter);
    assert_eq!(shell.composer.draft().text(), prompts[picked], "{case}");
    assert_eq!(shell.transcript, before(&live, prompts[picked]), "{case}");
    let there: Vec<bool> = (0..prompts.len()).map(|n| file(n).exists()).collect();
    let want: Vec<bool> = (0..prompts.len()).map(|n| n < picked).collect();
    assert_eq!(there, want, "{case}");

    // The conversation that the journal goes on with.
    shell.key(Key::CtrlU);
    shell.prompt("Go on.");
    drop(shell);
    let (_, records) = Writer::open(journal_in(root), root, Entrypoint::Shell).unwrap();
    let history = journal::reopen(records).history;
    let kept = history.iter().filter_map(|message| match message {
        Message::Summary(text) => {
            let at = text.find("Part ").unwrap();
            Some(text[at..at + 7].to_owned())
        }
        Message::User(line) if !line.starts_with('<') => Some(line.clone()),
        _ => None,
    });
    // The last compaction before the picked prompt covers the Turns up to its own.
    let last = (1..=compactions).rev().find(|&n| n < picked);
    let summary = last.map(|n| format!("Part {n}."));
    let from = last.map_or(0, |n| n + 1);
    let sent = prompts[from..picked].iter().map(|line| line.to_string());
    let want: Vec<String> = summary.into_iter().chain(sent).collect();
    let mut kept: Vec<String> = kept.collect();
    assert_eq!(kept.pop().as_deref(), Some("Go on."), "{case}");
    assert_eq!(kept, want, "{case}");
}
