//! Participants, lifelines and messages between two participants (ticket 91; research/
//! mermaid-fences.md, section 5, traced from `Ge`, `Bt`, `Ht`, `ue`, `Dt`, `Be`, `He`, `Ct` and
//! `Te`). The drawings of `sequence` and `pair` are the rows the reference drew
//! (fixtures/terminal/mermaid-fences-120x40.json, `seed-full-120`) less the reply's margin.

use super::*;

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}

/// The statements of a sequence diagram: its header, then `lines`.
fn statements(lines: &[&str]) -> Vec<String> {
    let mut statements = vec!["sequenceDiagram".to_owned()];
    statements.extend(owned(lines));
    statements
}

fn read(lines: &[&str]) -> Option<Sequence> {
    parse(&statements(lines))
}

fn drawn(lines: &[&str], cells: usize) -> Option<Vec<String>> {
    diagram(&statements(lines), cells)
}

/// The message a statement reads as, with `A` and `B` (in that order) known.
fn message(statement: &str) -> Option<Message> {
    let sequence = read(&["participant A", "participant B", statement])?;
    let [Step::Message(message)] = &sequence.steps[..] else {
        panic!("{statement}: {:?}", sequence.steps);
    };
    Some(message.clone())
}

#[test]
fn the_recorded_exchanges_draw_as_the_reference_drew_them() {
    assert_eq!(
        drawn(&["A->>B: ping"], 118).unwrap(),
        [
            "┌───┐   ┌───┐",
            "│ A │   │ B │",
            "└─┬─┘   └─┬─┘",
            "  │       │",
            "  │ ping  │",
            "  ├──────▶│",
            "  │       │",
        ]
    );
    assert_eq!(
        drawn(&["C-->>D: go"], 78).unwrap(),
        [
            "┌───┐   ┌───┐",
            "│ C │   │ D │",
            "└─┬─┘   └─┬─┘",
            "  │       │",
            "  │  go   │",
            "  ├┄┄┄┄┄┄▶│",
            "  │       │",
        ]
    );
}

#[test]
fn a_declaration_alone_draws_its_box_and_lifeline_with_no_footer() {
    let sequence = read(&["participant A"]).unwrap();
    assert_eq!(sequence.ids, ["A"]);
    assert_eq!(sequence.participants, [owned(&["A"])]);
    assert!(sequence.steps.is_empty());
    assert_eq!(
        drawn(&["participant A"], 80).unwrap(),
        ["┌───┐", "│ A │", "└─┬─┘", "  │"]
    );
}

#[test]
fn a_diagram_without_participants_declines() {
    assert_eq!(read(&[]), None);
    assert_eq!(drawn(&[], 80), None);
    assert_eq!(read(&["activate A"]), None);
}

#[test]
fn participants_and_actors_take_the_same_box_in_the_order_of_first_use() {
    let sequence = read(&["actor B", "A->>C: x", "participant D", "C->>B: y"]).unwrap();
    assert_eq!(sequence.ids, ["B", "A", "C", "D"]);
    assert_eq!(
        drawn(&["actor A", "participant B"], 80),
        drawn(&["participant A", "actor B"], 80)
    );
    // Spaces and punctuation belong to an identifier.
    let sequence = read(&["participant Big Bob!"]).unwrap();
    assert_eq!(sequence.ids, ["Big Bob!"]);
    assert_eq!(sequence.participants, [owned(&["Big Bob!"])]);
    // A participant met first in a message shows its label; only a declaration hides.
    let sequence = read(&["\"Ann\"->>B: x"]).unwrap();
    assert_eq!(sequence.ids, ["\"Ann\"", "B"]);
    assert_eq!(sequence.participants, [owned(&["Ann"]), owned(&["B"])]);
    assert_eq!(read(&["participant \"Ann\""]), None);
}

#[test]
fn a_known_or_invalid_identifier_cannot_be_declared() {
    for lines in [
        &["participant A", "actor A"][..],
        &["A->>B: x", "participant B"],
        &["participant A:B"],
        &["participant <A>"],
        &["actor A>"],
        &["participant"],
        &["participant  "],
    ] {
        assert_eq!(read(lines), None, "{lines:?}");
    }
}

#[test]
fn a_diagram_has_at_most_50_participants() {
    let declared: Vec<String> = (1..=51).map(|n| format!("participant N{n}")).collect();
    let lines =
        |count: usize| -> Vec<&str> { declared[..count].iter().map(String::as_str).collect() };
    assert_eq!(read(&lines(50)).unwrap().ids.len(), 50);
    assert_eq!(read(&lines(51)), None);
    // Participants a message brings count alike.
    let mut implicit = lines(49);
    implicit.push("N50->>N51: x");
    assert_eq!(read(&implicit), None);
    implicit.pop();
    implicit.push("N50->>N1: x");
    assert_eq!(read(&implicit).unwrap().ids.len(), 50);
}

#[test]
fn activations_of_known_participants_add_nothing() {
    let sequence = read(&["participant A", "activate A", "A->>B: x", "deactivate  B"]).unwrap();
    assert_eq!(sequence.ids, ["A", "B"]);
    assert_eq!(sequence.steps.len(), 1);
    assert_eq!(
        drawn(
            &["participant A", "activate A", "A->>B: ping", "deactivate A"],
            80
        ),
        drawn(&["A->>B: ping"], 80)
    );
    assert_eq!(read(&["participant A", "activate Z"]), None);
    assert_eq!(read(&["activate A", "participant A"]), None);
}

#[test]
fn what_ticket_92_draws_keeps_the_source_until_then() {
    for line in [
        "autonumber",
        "loop twice",
        "alt",
        "else",
        "end",
        "participant A as Ann",
        "actor B as Bob",
        "note over A: x",
        "Note left of A: x",
        "note right of B: x",
        "A->>A: self",
        "A--)A: next<br>one",
    ] {
        assert_eq!(read(&["A->>B: x", line]), None, "{line}");
    }
}

#[test]
fn every_message_operator_reads_in_both_directions() {
    use Head::{Arrow, Async, Cross, Open};
    use Stroke::{Dotted, Solid};
    for (operator, stroke, head) in [
        ("-->>", Dotted, Arrow),
        ("->>", Solid, Arrow),
        ("--x", Dotted, Cross),
        ("--)", Dotted, Async),
        ("-->", Dotted, Open),
        ("-x", Solid, Cross),
        ("-)", Solid, Async),
        ("->", Solid, Open),
    ] {
        for (statement, from, to) in [
            (format!("A{operator}B: hi"), 0, 1),
            (format!("B{operator}A: hi"), 1, 0),
        ] {
            assert_eq!(
                message(&statement),
                Some(Message {
                    from,
                    to,
                    text: owned(&["hi"]),
                    stroke,
                    head,
                }),
                "{statement}"
            );
        }
    }
}

#[test]
fn the_first_operator_at_the_first_hyphen_that_starts_one_wins() {
    let read_as = |statement: &str| {
        let sequence = read(&[statement]).unwrap();
        let [Step::Message(message)] = &sequence.steps[..] else {
            panic!("{statement}");
        };
        (sequence.ids.clone(), message.stroke, message.head)
    };
    assert_eq!(
        read_as("A-->>B: x"),
        (owned(&["A", "B"]), Stroke::Dotted, Head::Arrow)
    );
    assert_eq!(
        read_as("A--xB: x"),
        (owned(&["A", "B"]), Stroke::Dotted, Head::Cross)
    );
    // A hyphen that starts no operator belongs to the sender.
    assert_eq!(
        read_as("A-B->>C: x"),
        (owned(&["A-B", "C"]), Stroke::Solid, Head::Arrow)
    );
    assert_eq!(
        read_as("my A->>B: x"),
        (owned(&["my A", "B"]), Stroke::Solid, Head::Arrow)
    );
}

#[test]
fn a_receiver_loses_one_sign() {
    for (statement, receiver) in [
        ("A->>+B: x", "B"),
        ("A->>-B: x", "B"),
        ("A->> + B: x", "B"),
        ("A->>+-B: x", "-B"),
        ("A->>++B: x", "+B"),
    ] {
        let sequence = read(&[statement]).unwrap();
        assert_eq!(sequence.ids, ["A", receiver], "{statement}");
    }
}

#[test]
fn a_message_text_is_the_label_after_the_first_colon() {
    for (statement, text) in [
        ("A->>B:", &[""][..]),
        ("A->>B:   ", &[""]),
        ("A->>B: one<br>two", &["one", "two"]),
        ("A->>B: one<BR/><br />", &["one", "", ""]),
        ("A->>B: a: b:c", &["a: b:c"]),
        ("A->>B: \"quoted\"", &["quoted"]),
    ] {
        assert_eq!(
            message(statement).map(|message| message.text),
            Some(owned(text)),
            "{statement}"
        );
    }
}

#[test]
fn a_statement_that_is_no_message_keeps_the_source() {
    for statement in [
        "->>B: x",
        "<A>->>B: x",
        "A<<->>B: hi",
        "A->>>B: x",
        "A->>B->>C: x",
        "A->>: x",
        "A->>B",
        "A=>B: x",
        "A--B: x",
        "A: ->>B",
        "hello",
    ] {
        assert_eq!(read(&[statement]), None, "{statement}");
    }
}

#[test]
fn a_diagram_has_at_most_400_steps() {
    let messages = |count: usize| vec!["A->>B: x"; count];
    assert_eq!(read(&messages(400)).unwrap().steps.len(), 400);
    assert_eq!(read(&messages(401)), None);
    // Four hundred messages lay out; the fence still keeps its source past 300 rows.
    let rows = drawn(&messages(400), 118).unwrap();
    assert_eq!(rows.len(), 3 + 1 + 400 * 3);
    assert_eq!(drawn(&messages(401), 118), None);
    for count in [400, 401] {
        let body = format!("sequenceDiagram\n{}", messages(count).join("\n"));
        assert_eq!(
            super::super::render(&body, 118, &super::super::diagram),
            None
        );
    }
}

#[test]
fn unequal_labels_set_the_room_beside_and_between_the_boxes() {
    let sequence = read(&["participant A", "participant Longer", "A->>Longer: hi"]).unwrap();
    assert_eq!(
        layout(&sequence),
        Layout {
            centres: vec![2, 12],
            width: 18,
        }
    );
    assert_eq!(
        drawn(
            &["participant A", "participant Longer", "A->>Longer: hi"],
            80
        )
        .unwrap(),
        [
            "┌───┐  ┌────────┐",
            "│ A │  │ Longer │",
            "└─┬─┘  └────┬───┘",
            "  │         │",
            "  │   hi    │",
            "  ├────────▶│",
            "  │         │",
        ]
    );
}

#[test]
fn a_message_reserves_its_text_and_four_cells_between_centres() {
    let sequence = read(&["A->>B: a long message"]).unwrap();
    assert_eq!(
        layout(&sequence),
        Layout {
            centres: vec![2, 20],
            width: 24,
        }
    );
    // Text and four cells exactly: no growth.
    let sequence = read(&["A->>B: four"]).unwrap();
    assert_eq!(layout(&sequence).centres, [2, 10]);
    let sequence = read(&["A->>B: fives"]).unwrap();
    assert_eq!(layout(&sequence).centres, [2, 11]);
}

#[test]
fn a_span_over_another_participant_grows_its_last_gap() {
    let long = format!("A->>C: {}", "m".repeat(20));
    let sequence = read(&["participant A", "participant B", "participant C", &long]).unwrap();
    assert_eq!(
        layout(&sequence),
        Layout {
            centres: vec![2, 10, 26],
            width: 30,
        }
    );
    // Leftward alike; a later message the span already covers grows nothing.
    let back = format!("C->>A: {}", "m".repeat(20));
    let sequence = read(&[
        "participant A",
        "participant B",
        "participant C",
        &back,
        "A->>C: x",
        "A->>B: y",
    ])
    .unwrap();
    assert_eq!(layout(&sequence).centres, [2, 10, 26]);
    // The text is centred between the outer lifelines and covers B's; the arrow crosses it.
    let rows = drawn(
        &["participant A", "participant B", "participant C", &long],
        80,
    )
    .unwrap();
    assert_eq!(rows[3], "  │       │               │");
    assert_eq!(rows[4], format!("  │ {}  │", "m".repeat(20)));
    assert_eq!(rows[5], format!("  ├{}▶│", "─".repeat(22)));
    assert_eq!(rows[6], "  │       │               │");
}

#[test]
fn a_drawing_fits_its_exact_width_and_one_cell_less_declines() {
    assert_eq!(layout(&read(&["A->>B: ping"]).unwrap()).width, 14);
    assert!(drawn(&["A->>B: ping"], 14).is_some());
    assert_eq!(drawn(&["A->>B: ping"], 13), None);
}

/// Exercise the scanner, sequence layout and replacement together. A decline must leave both
/// delimiters, the entire body and the surrounding paragraphs alone.
fn check_fence(statements: &str, columns: usize, draws: bool) {
    let source = format!("Before\n\n```mermaid\nsequenceDiagram\n{statements}\n```\n\nAfter");
    let shown = super::super::shown(&source, Some(columns));
    if draws {
        assert!(shown.contains("```mermaid · sequence diagram\n"));
    } else {
        assert_eq!(shown, source);
    }
}

#[test]
fn a_sequence_fence_keeps_its_source_on_a_miss_or_overflow() {
    check_fence("", 80, false);
    check_fence("A->>B: ping\nunknown", 80, false);
    let participants = (1..=50)
        .map(|n| format!("participant N{n}"))
        .collect::<Vec<_>>()
        .join("\n");
    check_fence(&participants, 600, true);
    check_fence(&format!("{participants}\nactor extra"), 600, false);
    check_fence(&"A->>B: ping\n".repeat(401), 80, false);
    // The 14-cell drawing needs the two-cell reply margin. At 80 columns a message can
    // occupy 68 cells (the two boxes and the gap reservation account for ten more).
    check_fence("A->>B: ping", 16, true);
    check_fence("A->>B: ping", 15, false);
    check_fence(&format!("A->>B: {}", "界".repeat(34)), 80, true);
    check_fence(&format!("A->>B: {}a", "界".repeat(34)), 80, false);
}

#[test]
fn only_steps_count_and_only_unnested_semicolons_split_a_message() {
    let activations = "activate A;".repeat(401);
    check_fence(&format!("actor A;{activations}A->>B: ok"), 80, true);
    check_fence("A->>B: x;unknown", 80, false);
    check_fence("A->>B: (x;unknown)", 80, true);
    check_fence("A->>B: [(x);unknown]", 80, true);
    check_fence("A->>B: [(x)];unknown", 80, false);
}

#[test]
fn a_sequence_fence_draws_up_to_20000_units_and_300_rows() {
    // The header and LF take 16 units, the message takes nine including the surrogate pair.
    let message = |spaces| format!("A->>B: 𝔸{}", " ".repeat(spaces));
    check_fence(&message(19_975), 80, true);
    check_fence(&message(19_976), 80, false);
    // Four header and lifeline rows, the text, a stroke and a spare row.
    let multiline = |lines| format!("A->>B: {}", vec!["a"; lines].join("<br>"));
    check_fence(&multiline(294), 80, true);
    check_fence(&multiline(295), 80, false);
}

#[test]
fn a_sequence_drawing_can_grow_the_reply_to_60000_units() {
    // 30 units for the opening line including LF, three rows of 13 cells and four of 11,
    // seven line breaks and three closing ticks.
    let reply = |padding| {
        format!(
            "{}\n```mermaid\nsequenceDiagram\nA->>B: ping\n```",
            "p".repeat(padding)
        )
    };
    let at = reply(59_876);
    let shown = super::super::shown(&at, Some(80));
    assert_eq!(shown.encode_utf16().count(), 60_000);
    let over = reply(59_877);
    assert_eq!(super::super::shown(&over, Some(80)), over);
}

#[test]
fn a_drawing_of_at_most_400000_cells_is_made() {
    // Two participants and one message of `lines` lines `cells` wide: the message's span is the
    // text and four, the boxes add six, and the rows are the header's three, the spare row and
    // the message's lines and two.
    let message = |lines: usize, cells: usize| {
        let text = vec!["a".repeat(cells); lines].join("<br>");
        format!("A->>B: {text}")
    };
    // 1,000 by 400.
    let at = message(394, 990);
    let rows = drawn(&[&at], 1_000).unwrap();
    assert_eq!(rows.len(), 400);
    assert_eq!(layout(&read(&[&at]).unwrap()).width, 1_000);
    // 57,143 by 7 is 400,001.
    let over = message(1, 57_133);
    assert_eq!(layout(&read(&[&over]).unwrap()).width, 57_143);
    assert_eq!(drawn(&[&over], 57_143), None);
}

#[test]
fn messages_draw_their_strokes_and_heads_toward_the_receiver() {
    for (statement, arrow) in [
        ("A->>B: hi", "  ├──────▶│"),
        ("A-->>B: hi", "  ├┄┄┄┄┄┄▶│"),
        ("A-xB: hi", "  ├──────x│"),
        ("A--xB: hi", "  ├┄┄┄┄┄┄x│"),
        ("A-)B: hi", "  ├──────>│"),
        ("A--)B: hi", "  ├┄┄┄┄┄┄>│"),
        ("A->B: hi", "  ├───────│"),
        ("A-->B: hi", "  ├┄┄┄┄┄┄┄│"),
        ("B->>A: hi", "  │◀──────┤"),
        ("B-->>A: hi", "  │◀┄┄┄┄┄┄┤"),
        ("B-xA: hi", "  │x──────┤"),
        ("B--xA: hi", "  │x┄┄┄┄┄┄┤"),
        ("B-)A: hi", "  │<──────┤"),
        ("B--)A: hi", "  │<┄┄┄┄┄┄┤"),
        ("B->A: hi", "  │───────┤"),
        ("B-->A: hi", "  │┄┄┄┄┄┄┄┤"),
    ] {
        let rows = drawn(&["participant A", "participant B", statement], 80).unwrap();
        assert_eq!(rows[4], "  │  hi   │", "{statement}");
        assert_eq!(rows[5], arrow, "{statement}");
        assert_eq!(rows[6], "  │       │", "{statement}");
        assert_eq!(rows.len(), 7, "{statement}");
    }
}

#[test]
fn message_lines_are_centred_with_the_offset_floored() {
    assert_eq!(
        drawn(&["A->>B: one<br>four<br>"], 80).unwrap()[3..],
        [
            "  │       │",
            "  │  one  │",
            "  │ four  │",
            "  │       │",
            "  ├──────▶│",
            "  │       │",
        ]
    );
}

#[test]
fn the_header_is_as_tall_as_the_tallest_label_and_centres_each() {
    // Ticket 92's aliases give a participant more lines; the header and the boxes are drawn here.
    let sequence = Sequence {
        ids: owned(&["A", "B"]),
        participants: vec![owned(&["A"]), owned(&["B", "bb"])],
        steps: Vec::new(),
    };
    assert_eq!(
        draw(&sequence, 80).unwrap(),
        [
            "┌───┐  ┌────┐",
            "│ A │  │ B  │",
            "│   │  │ bb │",
            "└─┬─┘  └──┬─┘",
            "  │       │",
        ]
    );
}
