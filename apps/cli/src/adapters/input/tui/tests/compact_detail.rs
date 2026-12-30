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
    std::fs::create_dir_all(root.join("child")).unwrap();
    let settings = r#"{"autoCompactWindow":100000}"#;
    std::fs::write(root.join(".ryuzi/settings.json"), settings).unwrap();
    let launch = Launch {
        allow: vec![Rule::parse("Write").unwrap()],
        deny: vec![Rule::parse("Bash(echo denied)").unwrap()],
        ..Default::default()
    };
    let places = Places {
        working: vec![root.to_path_buf()],
        home: None,
    };
    let files = [
        "a.txt",
        "b.txt",
        "c.txt",
        "notes1.txt",
        "notes2.txt",
        "notes3.txt",
        "child/notes4.txt",
    ];
    let files = files.map(|name| (root.join(name), b"notes\n".to_vec()));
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
    let named = |row: &String| match row.rsplit_once(MAIN_SEPARATOR) {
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

/// The reply of compact-detail-thinking-120x40.json whose blocks are `recorded`, in `root`.
fn scripted(root: &Path, recorded: &serde_json::Value) -> Vec<Content> {
    let blocks = recorded.as_array().unwrap().iter();
    let blocks = blocks.map(|block| block.as_str().unwrap());
    let path = |name: &str| {
        root.join(name.replace('\\', std::path::MAIN_SEPARATOR_STR))
            .to_str()
            .unwrap()
            .to_owned()
    };
    blocks
        .filter(|block| !block.starts_with('('))
        .map(|block| {
            let words: Vec<&str> = block.split(' ').collect();
            match words[0] {
                "thinking:" => {
                    let said = block["thinking: ".len()..].split(" (").next();
                    one_transcript::thought(said.unwrap())
                }
                "Read" => read_call(words[1], &path(words[1])),
                "Write" => write_call(words[1], &path(words[1]), "new\n"),
                "Bash" => bash_call("denied", "echo denied", "Say it"),
                _ => Content::Text(block.into()),
            }
        })
        .collect()
}

/// What the rows of a detailed transcript draw from the second prompt on, in order: each
/// thinking, call, file, words and the summary by its name.
fn drawn_from(rows: &[String]) -> Vec<String> {
    let last = |row: &str| {
        let name = row.trim_end_matches(')').rsplit(['\\', '/', '(']).next();
        name.unwrap().to_owned()
    };
    rows.iter()
        .filter_map(|row| match row.as_str() {
            row if row.contains("echo denied") && !row.contains("Permission to") => {
                Some("denied".to_owned())
            }
            "● Reply one." => None,
            row if row.contains("Loaded child") => Some("loaded".to_owned()),
            row if ["● Read(", "● Write("]
                .iter()
                .any(|call| row.starts_with(call)) =>
            {
                Some(last(row))
            }
            row if ["● ", "∴ "].iter().any(|mark| row.starts_with(mark)) => {
                Some(row.to_owned())
            }
            _ => None,
        })
        .collect()
}

/// The rows of the second Turn in the short transcript, without the files the reference's next
/// request carries again and the seconds of the thinking.
fn second_turn(rows: &[String]) -> Vec<String> {
    let prompt = rows.iter().position(|row| row == "❯ Second prompt.");
    let head = rows
        .iter()
        .position(|row| row.contains(".jsonl") || row.contains("PathRest}"));
    let from = prompt.or(head).unwrap() + 1;
    let ended = |row: &&String| !row.starts_with("✻ ") && !row.starts_with("● Reply two.");
    let rows = rows[from..].iter().take_while(ended);
    let carried = |row: &&String| !row.is_empty() && !row.ends_with(" (1 line)");
    rows.filter(carried)
        .map(|row| match row.split_once("Thought for ") {
            Some((_, timed)) => format!("  Thought{}", timed.trim_start_matches(char::is_numeric)),
            None => row.replace("CLAUDE.md", "AGENTS.md").replace(
                r"child\AGENTS.md",
                &format!("child{MAIN_SEPARATOR}AGENTS.md"),
            ),
        })
        .collect()
}

/// compact-detail-thinking-120x40.json: the summary stands above everything that draws the round
/// the compaction keeps, its thinking first, and the short row counts that thinking no more. The
/// reopened Session shows the same.
#[test]
fn a_summary_stands_above_the_thinking_of_the_kept_round() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/context/compact-detail-thinking-120x40.json"
    ))
    .unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    assert_eq!(launches.len(), 32);
    let mut wrong = Vec::new();
    for launch in launches {
        assert_eq!(launch["reopenedAsLive"], true);
        let name = launch["name"].as_str().unwrap();
        let recorded = |label: &str| -> Vec<String> {
            let mut snapshots = launch["snapshots"].as_array().unwrap().iter();
            let snapshot = snapshots.find(|snapshot| snapshot["label"] == label);
            let rows = snapshot.map(|snapshot| snapshot["rows"].as_object().unwrap().clone());
            let mut rows: Vec<_> = rows.into_iter().flatten().collect();
            rows.sort_by_key(|(at, _)| at.parse::<usize>().unwrap());
            let rows = rows
                .into_iter()
                .map(|(_, row)| row.as_str().unwrap().to_owned());
            rows.collect()
        };
        // The page above and the last one share rows.
        let mut want = drawn_from(&recorded("up1"));
        let page = drawn_from(&recorded("detail"));
        let shared = (0..=want.len().min(page.len())).rev();
        let mut shared = shared.filter(|&n| want[want.len() - n..] == page[..n]);
        want.extend_from_slice(&page[shared.next().unwrap()..]);

        let scratch = Scratch::new(&format!("compact-{name}"));
        let root = &scratch.0;
        let classic = launch["renderer"] == "classic";
        let renderer = match classic {
            true => Renderer::Classic,
            false => Renderer::Fullscreen,
        };
        let mut provider = anthropic();
        provider.input_tokens = 10;
        let mut asked = "Second prompt.".to_owned();
        let mut turns = Vec::new();
        for reply in launch["replies"].as_array().unwrap() {
            let blocks = scripted(root, reply);
            let filled = |block: &serde_json::Value| block.as_str().unwrap().starts_with("(its ");
            if reply.as_array().unwrap().iter().any(filled) {
                provider.prompt_tokens.insert(asked.clone(), 100_000);
            }
            let call = blocks.iter().find_map(|block| match block {
                Content::ToolUse(call) => Some(call.id.clone()),
                _ => None,
            });
            asked = call.unwrap_or(asked);
            turns.push(blocks);
        }
        let (mut first, mut second) = (Boot::default(), Boot::default());
        let provider = provider.turns(turns);
        let (mut shell, _) = small_shell(&mut first, root, provider, renderer);
        let nested = one_transcript::Nested(root.clone());
        shell.conversation.attach_reads(Box::new(nested));
        for line in launch["lines"].as_array().unwrap() {
            shell.prompt(line.as_str().unwrap());
        }
        let live = one_transcript::compared(&shell.transcript);
        for reopened in [false, true] {
            if reopened {
                drop(shell);
                shell = small_shell(&mut second, root, anthropic(), renderer).0;
                assert_eq!(one_transcript::compared(&shell.transcript), live, "{name}");
            }
            let short = second_turn(&match classic {
                true => {
                    // The short screen leaves the summary out.
                    let summary = |entry: &&Entry| !matches!(entry, Entry::Summary(_));
                    let rows = shell.transcript.iter().filter(summary);
                    let rows = rows.flat_map(|entry| entry.transcript_rows(WIDTH, false, true));
                    rows.map(|row| row.trim_end().to_owned()).collect()
                }
                false => shell.screen_at(WIDTH, 200),
            });
            let label = ["two", "compact"][usize::from(name.contains("-turn"))];
            let mut want_short = second_turn(&recorded(label));
            // Why a call did not run has no rows here.
            want_short.retain(|row| {
                let why = ["Not run · permission denied", "│ Reason: "];
                !why.iter().any(|why| row.contains(why))
            });
            let same = match name {
                // Thinking that took no measured time in the recording.
                "fullscreen-between" | "classic-between" => true,
                // A call that did not run joins no reads
                // (f02-terminal-interaction, the grouped row).
                "fullscreen-refused-later" => true,
                // It has the same rows in classic, where the reference draws the call.
                "classic-refused" | "classic-refused-later" => true,
                _ => short == want_short,
            };
            if !same {
                wrong.push(format!("{name} {reopened} {short:#?} {want_short:#?}"));
            }
            shell.key(Key::CtrlO);
            let mut shown = drawn_from(&shell.screen_at(WIDTH, 200));
            if name.contains("-between") {
                // Thinking between two calls of one message is drawn above the first of them.
                let thought = shown.iter().position(|row| row.starts_with("∴ ")).unwrap();
                assert!(shown[thought - 1].contains("Compact summary"), "{shown:#?}");
                shown.swap(thought, thought + 1);
            }
            if shown != want {
                wrong.push(format!("{name} {reopened} {shown:#?} {want:#?}"));
            }
            shell.key(Key::CtrlO);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The paced launches of compact-detail-thinking-120x40.json: the thinking that starts what the
/// compaction keeps has no time in the rows that count it, and one by itself a second.
#[test]
fn the_thinking_of_the_kept_round_loses_its_time() {
    let fixture = include_str!(
        "../../../../../../../tests/fixtures/context/compact-detail-thinking-120x40.json"
    );
    let fixture: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let recorded = |name: &str, label: &str| -> String {
        let mut launches = fixture["launches"].as_array().unwrap().iter();
        let launch = launches.find(|launch| launch["name"] == name).unwrap();
        let mut snapshots = launch["snapshots"].as_array().unwrap().iter();
        let rows = snapshots.find(|snapshot| snapshot["label"] == label);
        let mut rows = rows.unwrap()["rows"].as_object().unwrap().values();
        let counts = |row: &&serde_json::Value| {
            ["  Thought ", "  Read "]
                .iter()
                .any(|start| row.as_str().unwrap().starts_with(start))
        };
        rows.find(counts).unwrap().as_str().unwrap().to_owned()
    };
    let thought = |n: usize| {
        let took = Duration::from_secs(1 << n);
        grouped::Folded::thought(format!("THOUGHT-{n}"), took)
    };
    let read = |n: usize| grouped::Folded {
        id: format!("r{n}"),
        kind: grouped::Kind::Read,
        path: Some(format!("notes{n}.txt")),
        failed: false,
        detail: None,
    };
    let asked = |n: usize| read_call(&format!("r{n}"), "notes.txt");
    // As the engine keeps it, with its time.
    let timed = |n: usize| match one_transcript::thought(&format!("THOUGHT-{n}")) {
        Content::Thinking {
            thinking,
            signature,
            origin,
            ..
        } => Content::Thinking {
            thinking,
            signature,
            origin,
            took: Some(Duration::from_secs(1 << n)),
        },
        _ => unreachable!(),
    };
    let words = || Content::Text("Reply two.".into());
    let (one, two) = (vec![thought(1), read(1)], vec![thought(2), read(2)]);
    let reply = || Entry::reply("Reply two.".into());
    // The entries as the compaction finds them, the reply it keeps and what joins them later.
    type Case = (&'static str, Vec<Entry>, Vec<Content>, Vec<grouped::Folded>);
    let cases: Vec<Case> = vec![
        (
            "rounds",
            vec![Entry::Group([one.clone(), two].concat())],
            vec![timed(2), asked(2)],
            vec![thought(3), read(3)],
        ),
        (
            "first",
            vec![Entry::Group(one.clone())],
            vec![timed(1), asked(1)],
            vec![read(2)],
        ),
        (
            "between",
            vec![Entry::Group(vec![read(1), read(2), thought(2), read(3)])],
            vec![asked(2), timed(2), asked(3)],
            vec![],
        ),
        (
            "turn",
            vec![
                Entry::Group([one, vec![thought(2)]].concat()),
                reply(),
                Entry::Row("✻ Worked for 6s · done 1:05 PM".into()),
            ],
            vec![timed(2), words()],
            vec![],
        ),
        (
            "turn-alone",
            vec![Entry::Group(vec![thought(1)]), reply()],
            vec![timed(1), words()],
            vec![],
        ),
    ];
    for (name, entries, kept, later) in cases {
        let mut entries = Entries::from(entries);
        let counted = |entries: &[Entry]| {
            let group = entries.iter().find_map(|entry| match entry {
                Entry::Group(members) => Some(grouped::summary(members)),
                _ => None,
            });
            group.unwrap()
        };
        let launch = format!("fullscreen-{name}-paced");
        if name.starts_with("turn") {
            assert_eq!(counted(&entries), recorded(&launch, "two"), "{name}");
        }
        let end = entries.len();
        let kept = Message::AssistantBlocks(kept);
        rewind::insert_summary(&mut entries, &mut [], "S".into(), Some(&kept), end);
        if let Some(Entry::Group(members)) = entries.last_mut() {
            members.extend(later);
        }
        let label = ["two", "compact"][usize::from(name.starts_with("turn"))];
        assert_eq!(counted(&entries), recorded(&launch, label), "{name}");
    }
}

/// A group that a call which did not run closed takes no summary: that stands above the kept call,
/// in an entry of its own.
#[test]
fn a_summary_joins_no_group_that_a_refused_call_closed() {
    let scratch = Scratch::new("compact-detail-closed");
    let (mut first, mut second) = (Boot::default(), Boot::default());
    let mut refused = vec![one_transcript::thought("Say it.")];
    refused.push(bash_call("denied", "echo denied", "Say it"));
    let read = read_call("a.txt", scratch.0.join("a.txt").to_str().unwrap());
    let summary = text("<summary>Condensed.</summary>");
    let mut provider = anthropic();
    provider.input_tokens = 10;
    provider.prompt_tokens = [("denied".to_owned(), 100_000)].into();
    let provider = provider.turns(vec![refused, vec![read], summary, text("Done.")]);
    let (mut shell, _) = small_shell(&mut first, &scratch.0, provider, Renderer::Fullscreen);
    shell.prompt("Go.");
    let live = one_transcript::compared(&shell.transcript);
    let at = shell
        .transcript
        .iter()
        .position(|e| matches!(e, Entry::Summary(_)));
    let around = &shell.transcript[at.unwrap() - 1..at.unwrap() + 2];
    let [Entry::Group(closed), _, Entry::Group(kept)] = around else {
        panic!("{around:#?}");
    };
    assert!(grouped::closed(closed), "{closed:#?}");
    assert_eq!(kept.len(), 1, "{kept:#?}");
    drop(shell);
    let (again, _) = small_shell(&mut second, &scratch.0, anthropic(), Renderer::Fullscreen);
    assert_eq!(one_transcript::compared(&again.transcript), live);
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
    // The Turn's thread gives the journal up once its request has ended.
    let since = Instant::now();
    while Writer::open(journal_in(&scratch.0), &scratch.0, Entrypoint::Shell).is_err() {
        assert!(since.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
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
    shell.transcript = transcript.into();
    let mut classic = Classic {
        drawing: Drawing {
            screen: Screen::Classic(0),
            message: None,
            shown: None,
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
