//! Participants, lifelines and messages between two participants (ticket 91), and aliases,
//! numbering, frames, notes and self messages (ticket 92; research/mermaid-fences.md, section 5,
//! traced from `Ge`, `Bt`, `Ht`, `_t`, `ue`, `Dt`, `X`, `Be`, `he`, `He`, `Pe`, `Ct` and `Te`).
//! The drawings of `sequence`, `pair`, `exchange`, `notes` and `self` are the rows the reference
//! drew (fixtures/terminal/mermaid-fences-120x40.json, `seed-full-120` and `more-full-120`) less
//! the reply's margin.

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

/// The statements ticket 91 left as source draw now where they are well formed; after a message
/// between `A` and `B`, an open or unopened frame and a declaration of a known participant still
/// keep the source.
#[test]
fn the_statements_ticket_91_kept_as_source_draw_when_well_formed() {
    for lines in [
        &["A->>B: x", "autonumber"][..],
        &["A->>B: x", "loop twice", "end"],
        &["A->>B: x", "alt", "else", "end"],
        &["participant A as Ann", "A->>B: x"],
        &["actor B as Bob", "A->>B: x"],
        &["A->>B: x", "note over A: x"],
        &["A->>B: x", "Note left of A: x"],
        &["A->>B: x", "note right of B: x"],
        &["A->>B: x", "A->>A: self"],
        &["A->>B: x", "A--)A: next<br>one"],
    ] {
        assert!(read(lines).is_some(), "{lines:?}");
        assert!(drawn(lines, 80).is_some(), "{lines:?}");
    }
    for line in [
        "loop twice",
        "alt",
        "else",
        "end",
        "participant A as Ann",
        "actor B as Bob",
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

#[test]
fn the_recorded_exchange_notes_and_self_draw_as_the_reference_drew_them() {
    let exchange = [
        "participant A as Ada",
        "actor B as Bob",
        "autonumber",
        "loop twice",
        "A->>B: ask",
        "B-->>A: say",
        "end",
        "note over A,B: done",
    ];
    let rows = [
        "┌─────┐   ┌─────┐",
        "│ Ada │   │ Bob │",
        "└──┬──┘   └──┬──┘",
        "   │         │",
        "── loop twice ────",
        "   │         │",
        "   │ 1. ask  │",
        "   ├────────▶│",
        "   │         │",
        "   │ 2. say  │",
        "   │◀┄┄┄┄┄┄┄┄┤",
        "   │         │",
        "── end ───────────",
        "   │         │",
        " ┌─────────────┐",
        " │    done     │",
        " └─────────────┘",
        "   │         │",
    ];
    // The same drawing at 120 and at 80 columns.
    assert_eq!(drawn(&exchange, 118).unwrap(), rows);
    assert_eq!(drawn(&exchange, 78).unwrap(), rows);
    assert_eq!(
        drawn(
            &["actor A as Ann", "A->>B: send", "note over A,B: read"],
            118
        )
        .unwrap(),
        [
            "┌─────┐   ┌───┐",
            "│ Ann │   │ B │",
            "└──┬──┘   └─┬─┘",
            "   │        │",
            "   │  send  │",
            "   ├───────▶│",
            "   │        │",
            "┌────────────┐",
            "│    read    │",
            "└────────────┘",
            "   │        │",
        ]
    );
    assert_eq!(
        drawn(&["A--)A: next<br>one", "A-xB: stop"], 78).unwrap(),
        [
            "┌───┐   ┌───┐",
            "│ A │   │ B │",
            "└─┬─┘   └─┬─┘",
            "  │       │",
            "  │ next  │",
            "  │ one   │",
            "  ├┄┄┄┐   │",
            "  │<┄┄┘   │",
            "  │       │",
            "  │ stop  │",
            "  ├──────x│",
            "  │       │",
        ]
    );
}

#[test]
fn a_declaration_splits_at_the_first_literal_as() {
    for (statement, id, label) in [
        ("participant A as Ann", "A", &["Ann"][..]),
        ("actor A as B as C", "A", &["B as C"]),
        ("participant A  as  Ann", "A", &["Ann"]),
        ("actor A as \"Ann<br>Lee\"", "A", &["Ann", "Lee"]),
        ("participant A as A", "A", &["A"]),
        // No space before `as`, or nothing after it once the statement is trimmed: no alias.
        ("participant as Ann", "as Ann", &["as Ann"]),
        ("participant A as", "A as", &["A as"]),
    ] {
        let sequence = read(&[statement]).unwrap_or_else(|| panic!("{statement}"));
        assert_eq!(sequence.ids, [id], "{statement}");
        assert_eq!(sequence.participants, [owned(label)], "{statement}");
    }
    // A tab is no literal ` as `: the whole remainder is the identifier, and its label (the tab
    // made a space) hides an identifier that is not a word.
    assert_eq!(read(&["participant A\tas Ann"]), None);
}

#[test]
fn a_declared_or_implicit_identifier_cannot_be_declared_again() {
    for lines in [
        &["A->>B: x", "participant A as Ann"][..],
        &["note over C: x", "actor C as Cy"],
        &["participant A as Ann", "participant A as Bob"],
        &["participant A as Ann", "actor A"],
    ] {
        assert_eq!(read(lines), None, "{lines:?}");
    }
    // A message names a participant by its identifier; an alias is no identifier.
    let sequence = read(&["participant A as Ann", "A->>B: x", "Ann->>A: y"]).unwrap();
    assert_eq!(sequence.ids, ["A", "B", "Ann"]);
    assert_eq!(
        sequence.participants,
        [owned(&["Ann"]), owned(&["B"]), owned(&["Ann"])]
    );
}

#[test]
fn a_hidden_identifier_is_a_word_of_at_most_16_cells() {
    for (id, reads) in [
        ("abcdefghijklmnop".to_owned(), true),
        ("abcdefghijklmnopq".to_owned(), false),
        ("界".repeat(8), true),
        ("界".repeat(9), false),
        ("a_1".to_owned(), true),
        ("A-B".to_owned(), false),
        ("A.B".to_owned(), false),
        ("Ann Lee".to_owned(), false),
    ] {
        let statement = format!("participant {id} as x");
        assert_eq!(read(&[&statement]).is_some(), reads, "{statement}");
    }
    // An identifier that shows itself hides nothing, whatever its characters.
    assert!(read(&["participant A-B as A-B"]).is_some());
}

#[test]
fn a_diagram_hides_at_most_128_cells() {
    // Eight identifiers of 16 cells each hide 128 cells; one more cell is too many.
    let declared: Vec<String> = ('a'..='h')
        .map(|last| format!("participant {}{last} as x", "a".repeat(15)))
        .collect();
    let mut lines: Vec<&str> = declared.iter().map(String::as_str).collect();
    assert_eq!(read(&lines).unwrap().ids.len(), 8);
    lines.push("participant z as y");
    assert_eq!(read(&lines), None);
    // The budget is checked after each statement: later statements that hide nothing do not help.
    lines.push("A->>B: x");
    assert_eq!(read(&lines), None);
    // Participants a message or a note brings hide nothing.
    lines.pop();
    lines.pop();
    lines.extend(["Zed->>Zed: x", "note over Why: y"]);
    assert_eq!(read(&lines).unwrap().ids.len(), 10);
}

/// The text of each message of `lines`, in order.
fn message_texts(lines: &[&str]) -> Vec<Vec<String>> {
    read(lines)
        .unwrap()
        .steps
        .into_iter()
        .filter_map(|step| match step {
            Step::Message(message) => Some(message.text),
            _ => None,
        })
        .collect()
}

#[test]
fn numbering_counts_every_message_from_one_on_its_first_line() {
    // `autonumber` after the messages numbers them all the same.
    assert_eq!(
        message_texts(&["A->>B: one", "B->>A: two", "autonumber"]),
        [owned(&["1. one"]), owned(&["2. two"])]
    );
    assert_eq!(
        message_texts(&["A->>B: one", "B->>A: two"]),
        [owned(&["one"]), owned(&["two"])]
    );
    let lines = [
        "autonumber",
        "A->>B: a<br>b",
        "note over A: n",
        "loop x",
        "A->>A: self",
        "end",
        "B-->>A:",
        "autonumber",
    ];
    assert_eq!(
        message_texts(&lines),
        [owned(&["1. a", "b"]), owned(&["2. self"]), owned(&["3. "])]
    );
    let steps = read(&lines).unwrap().steps;
    assert!(steps.contains(&Step::Note(Note {
        placement: Placement::Over,
        first: 0,
        last: 0,
        text: owned(&["n"]),
    })));
    assert!(steps.contains(&Step::Frame("loop x".to_owned())));
    // Only the exact statement numbers.
    for statement in ["autonumber 5", "Autonumber", "autonumber off"] {
        assert_eq!(read(&["A->>B: x", statement]), None, "{statement}");
    }
    // The number takes room between the lifelines.
    assert_eq!(layout(&read(&["A->>B: four"]).unwrap()).centres, [2, 10]);
    assert_eq!(
        layout(&read(&["autonumber", "A->>B: four"]).unwrap()).centres,
        [2, 13]
    );
}

#[test]
fn every_frame_opener_draws_a_rule_and_end_closes_it() {
    let rule = |label: &str| Step::Frame(label.to_owned());
    for opener in ["loop", "alt", "opt", "par", "critical", "break"] {
        let labelled = format!("{opener} cond");
        let steps = read(&["A->>B: x", &labelled, "A->>B: y", "end"])
            .unwrap()
            .steps;
        assert_eq!(steps.len(), 4, "{opener}");
        assert_eq!(steps[1], rule(&labelled));
        assert_eq!(steps[3], rule("end"));
        let steps = read(&["A->>B: x", opener, "end"]).unwrap().steps;
        assert_eq!(steps[1], rule(opener));
    }
    // The label is the whole statement as a label's lines, joined with spaces.
    let steps = read(&["A->>B: x", "loop\tx", "alt  a<br>b", "end", "end"])
        .unwrap()
        .steps;
    assert_eq!(steps[1], rule("loop x"));
    assert_eq!(steps[2], rule("alt  a b"));
    // No other word opens a frame, and the keywords match their case.
    for statement in ["loops x", "Loop x", "rect rgb(0,0,0)", "box Aqua", "end x"] {
        assert_eq!(read(&["A->>B: x", statement, "end"]), None, "{statement}");
    }
}

#[test]
fn branches_need_an_open_frame_of_any_kind() {
    let steps = read(&["participant A", "loop x", "else y", "end"])
        .unwrap()
        .steps;
    assert_eq!(
        steps,
        [
            Step::Frame("loop x".to_owned()),
            Step::Frame("else y".to_owned()),
            Step::Frame("end".to_owned()),
        ]
    );
    assert!(read(&["participant A", "par a", "and b", "option c", "else", "end"]).is_some());
    for branch in ["else", "and", "option o"] {
        assert_eq!(read(&["A->>B: x", branch]), None, "{branch}");
        assert_eq!(read(&["A->>B: x", "loop", "end", branch]), None, "{branch}");
    }
}

#[test]
fn frames_nest_and_must_balance() {
    let nested = read(&["participant A", "loop a", "alt b", "else c", "end", "end"]).unwrap();
    assert_eq!(nested.steps.len(), 5);
    for lines in [
        &["participant A", "loop a", "alt b", "end"][..],
        &["participant A", "loop a"],
        &["participant A", "loop a", "end", "end"],
        &["participant A", "end"],
        &["participant A", "end", "loop a"],
        // A frame alone has no participant.
        &["loop a", "end"],
    ] {
        assert_eq!(read(lines), None, "{lines:?}");
    }
}

#[test]
fn rules_notes_and_messages_count_toward_400_steps() {
    let mut lines = vec!["participant A"];
    for _ in 0..200 {
        lines.extend(["loop", "end"]);
    }
    assert_eq!(read(&lines).unwrap().steps.len(), 400);
    // The 400 steps lay out: the header, a spare row and two rows a rule.
    assert_eq!(drawn(&lines, 118).unwrap().len(), 3 + 1 + 400 * 2);
    // Numbering and activations are no steps.
    let mut more = lines.clone();
    more.extend(["autonumber", "activate A", "deactivate A"]);
    assert_eq!(read(&more).unwrap().steps.len(), 400);
    for extra in ["note over A: n", "A->>A: x", "A->>B: x"] {
        let mut over = lines.clone();
        over.push(extra);
        assert_eq!(read(&over), None, "{extra}");
        assert_eq!(drawn(&over, 118), None, "{extra}");
    }
    // A mix: a message, a note and 199 frames of two rules.
    let mut mixed = vec!["A->>A: x", "note over A: n"];
    for _ in 0..199 {
        mixed.extend(["alt", "end"]);
    }
    assert_eq!(read(&mixed).unwrap().steps.len(), 400);
    mixed.extend(["loop", "end"]);
    assert_eq!(read(&mixed), None);
}

#[test]
fn notes_read_their_keywords_in_any_case() {
    for (statement, placement) in [
        ("note over A: x", Placement::Over),
        ("NOTE OVER A: x", Placement::Over),
        ("Note Left Of A: x", Placement::Left),
        ("note RIGHT of A: x", Placement::Right),
        ("nOtE\tover  A: x", Placement::Over),
    ] {
        let sequence = read(&["participant A", statement]).unwrap();
        assert_eq!(
            sequence.steps,
            [Step::Note(Note {
                placement,
                first: 0,
                last: 0,
                text: owned(&["x"]),
            })],
            "{statement}"
        );
    }
    for statement in [
        "note leftof A: x",
        "note left  of A: x",
        "notes over A: x",
        "note over: x",
        "note above A: x",
    ] {
        assert_eq!(read(&["participant A", statement]), None, "{statement}");
    }
}

/// The one note `lines` make, and the identifiers they know.
fn note(lines: &[&str]) -> (Vec<String>, Note) {
    let sequence = read(lines).unwrap_or_else(|| panic!("{lines:?}"));
    let notes: Vec<Note> = sequence
        .steps
        .into_iter()
        .filter_map(|step| match step {
            Step::Note(note) => Some(note),
            _ => None,
        })
        .collect();
    let [note] = &notes[..] else {
        panic!("{lines:?}: {notes:?}");
    };
    (sequence.ids, note.clone())
}

#[test]
fn a_note_names_its_participants_before_the_first_colon() {
    let over = |first, last, text: &[&str]| Note {
        placement: Placement::Over,
        first,
        last,
        text: owned(text),
    };
    // Unknown participants are made in the order the note names them; the ends are sorted.
    assert_eq!(
        note(&["note over B,A: x"]),
        (owned(&["B", "A"]), over(0, 1, &["x"]))
    );
    assert_eq!(
        note(&["participant A", "participant B", "note over B,A: x"]).1,
        over(0, 1, &["x"])
    );
    assert_eq!(
        note(&[
            "participant A",
            "participant B",
            "participant C",
            "note over C , A : x"
        ])
        .1,
        over(0, 2, &["x"])
    );
    assert_eq!(note(&["note over A,A: x"]).1, over(0, 0, &["x"]));
    assert_eq!(
        note(&["note left of Z: x"]),
        (
            owned(&["Z"]),
            Note {
                placement: Placement::Left,
                first: 0,
                last: 0,
                text: owned(&["x"]),
            }
        )
    );
    // The text is a label from after the first colon.
    assert_eq!(
        note(&["note over A: a: b<br>c"]).1,
        over(0, 0, &["a: b", "c"])
    );
    assert_eq!(note(&["note over A:"]).1, over(0, 0, &[""]));
    for statement in [
        "note over A,B,C: x",
        "note left of A,B: x",
        "note right of A,B: x",
        "note over A",
        "note over A x",
        "note over A,: x",
        "note over ,A: x",
        "note over A,<B>: x",
    ] {
        assert_eq!(read(&[statement]), None, "{statement}");
    }
}

#[test]
fn notes_beside_a_participant_reserve_their_room() {
    let right = ["participant A", "note right of A: hi"];
    assert_eq!(
        layout(&read(&right).unwrap()),
        Layout {
            centres: vec![2],
            width: 11,
        }
    );
    assert_eq!(
        drawn(&right, 80).unwrap(),
        [
            "┌───┐",
            "│ A │",
            "└─┬─┘",
            "  │",
            "  │ ┌────┐",
            "  │ │ hi │",
            "  │ └────┘",
            "  │",
        ]
    );
    let left = ["participant A", "note left of A: hi"];
    assert_eq!(
        layout(&read(&left).unwrap()),
        Layout {
            centres: vec![7],
            width: 11,
        }
    );
    assert_eq!(
        drawn(&left, 80).unwrap(),
        [
            "     ┌───┐",
            "     │ A │",
            "     └─┬─┘",
            "       │",
            "┌────┐ │",
            "│ hi │ │",
            "└────┘ │",
            "       │",
        ]
    );
    let over = ["participant A", "note over A: hi"];
    assert_eq!(
        layout(&read(&over).unwrap()),
        Layout {
            centres: vec![4],
            width: 9,
        }
    );
    assert_eq!(
        drawn(&over, 80).unwrap(),
        [
            "  ┌───┐",
            "  │ A │",
            "  └─┬─┘",
            "    │",
            " ┌────┐",
            " │ hi │",
            " └────┘",
            "    │",
        ]
    );
    // Between two participants a reservation takes one cell more than beside the drawing.
    let centres = |statement: &str| {
        layout(&read(&["participant A", "participant B", statement]).unwrap()).centres
    };
    assert_eq!(centres("note right of A: hi"), [2, 11]);
    assert_eq!(centres("note left of B: hi"), [2, 10]);
    assert_eq!(centres("note left of B: hi!"), [2, 11]);
}

#[test]
fn a_note_over_two_participants_widens_and_shifts_the_drawing() {
    // The note is the span and five wide; its left edge would be at -1, so every centre moves one
    // cell right and the drawing is one cell wider.
    let lines = ["participant A", "participant Bob", "note over A,Bob: x"];
    assert_eq!(
        layout(&read(&lines).unwrap()),
        Layout {
            centres: vec![3, 12],
            width: 17,
        }
    );
    assert_eq!(
        drawn(&lines, 17).unwrap(),
        [
            " ┌───┐   ┌─────┐",
            " │ A │   │ Bob │",
            " └─┬─┘   └──┬──┘",
            "   │        │",
            "┌────────────┐",
            "│     x      │",
            "└────────────┘",
            "   │        │",
        ]
    );
    assert_eq!(drawn(&lines, 16), None);
    // A longer note grows the span to its text, then the shift widens the drawing again.
    let long = [
        "participant A",
        "participant B",
        "note over A,B: a long note",
    ];
    assert_eq!(
        layout(&read(&long).unwrap()),
        Layout {
            centres: vec![3, 14],
            width: 18,
        }
    );
    assert_eq!(
        drawn(&long, 18).unwrap()[3..],
        [
            "   │          │",
            "┌──────────────┐",
            "│ a long note  │",
            "└──────────────┘",
            "   │          │",
        ]
    );
    // The note no longer fits one cell narrower, where the two participants alone would.
    assert_eq!(drawn(&long, 17), None);
    assert!(drawn(&["participant A", "participant B"], 14).is_some());
}

#[test]
fn a_note_can_end_at_the_last_column() {
    let lines = [
        "participant A as \"\"",
        "participant B as \"\"",
        "note over A,B: x",
    ];
    assert_eq!(
        layout(&read(&lines).unwrap()),
        Layout {
            centres: vec![2, 8],
            width: 11,
        }
    );
    assert_eq!(
        drawn(&lines, 11).unwrap(),
        [
            "┌──┐  ┌──┐",
            "│  │  │  │",
            "└─┬┘  └─┬┘",
            "  │     │",
            "┌─────────┐",
            "│    x    │",
            "└─────────┘",
            "  │     │",
        ]
    );
    assert_eq!(drawn(&lines, 10), None);
}

#[test]
fn a_frame_rule_fills_the_width_and_a_wider_label_widens_it() {
    let lines = ["participant A", "loop x", "end"];
    assert_eq!(layout(&read(&lines).unwrap()).width, 12);
    assert_eq!(
        drawn(&lines, 12).unwrap(),
        [
            "┌───┐",
            "│ A │",
            "└─┬─┘",
            "  │",
            "── loop x ──",
            "  │",
            "── end ─────",
            "  │",
        ]
    );
    assert_eq!(drawn(&lines, 11), None);
    // Narrower than the participants, a rule runs to their width.
    assert_eq!(
        drawn(&["participant A", "participant B", "opt", "end"], 80).unwrap()[4],
        "── opt ───────"
    );
}

#[test]
fn a_self_message_runs_four_cells_right_down_one_and_back() {
    for (operator, path, back) in [
        ("->>", "  ├───┐   │", "  │◀──┘   │"),
        ("-->>", "  ├┄┄┄┐   │", "  │◀┄┄┘   │"),
        ("-x", "  ├───┐   │", "  │x──┘   │"),
        ("--x", "  ├┄┄┄┐   │", "  │x┄┄┘   │"),
        ("-)", "  ├───┐   │", "  │<──┘   │"),
        ("--)", "  ├┄┄┄┐   │", "  │<┄┄┘   │"),
        ("->", "  ├───┐   │", "  │───┘   │"),
        ("-->", "  ├┄┄┄┐   │", "  │┄┄┄┘   │"),
    ] {
        let statement = format!("A{operator}A: hi");
        let rows = drawn(&["participant A", "participant B", &statement], 80).unwrap();
        assert_eq!(rows[4], "  │ hi    │", "{statement}");
        assert_eq!(rows[5], path, "{statement}");
        assert_eq!(rows[6], back, "{statement}");
        assert_eq!(rows[7], "  │       │", "{statement}");
        assert_eq!(rows.len(), 8, "{statement}");
    }
    // The last participant's self message runs past its lifeline into the room on the right.
    assert_eq!(
        drawn(&["A->>A: hi"], 80).unwrap(),
        [
            "┌───┐",
            "│ A │",
            "└─┬─┘",
            "  │",
            "  │ hi",
            "  ├───┐",
            "  │◀──┘",
            "  │",
        ]
    );
    // Each line of its text, then the two rows of its path and a spare row.
    assert_eq!(drawn(&["A->>A: a<br>bb"], 80).unwrap().len(), 3 + 1 + 2 + 3);
}

#[test]
fn a_self_message_reserves_its_text_and_two_cells_or_five() {
    let between = |statement: &str| {
        layout(&read(&["participant A", "participant B", statement]).unwrap()).centres
    };
    assert_eq!(between("A->>A: 12345"), [2, 10]);
    assert_eq!(between("A->>A: 123456"), [2, 11]);
    assert_eq!(between("A->>A:"), [2, 10]);
    let last = |statement: &str| layout(&read(&[statement]).unwrap()).width;
    assert_eq!(last("A->>A:"), 8);
    assert_eq!(last("A->>A: hi"), 8);
    assert_eq!(last("A->>A: 1234"), 9);
}

#[test]
fn steps_take_their_rows_below_the_header() {
    // The header's three rows and a spare row; a rule two, a message its lines and two, a self
    // message its lines and three, a note its lines and three.
    let lines = [
        "participant A",
        "participant B",
        "loop x",
        "A->>B: one<br>two",
        "A->>A: s",
        "note over A: n<br>m",
        "end",
    ];
    let rows = drawn(&lines, 80).unwrap();
    assert_eq!(rows.len(), 3 + 1 + 2 + 4 + 4 + 5 + 2);
    // Each step's spare row shows the lifelines.
    let lifelines = &rows[3];
    for spare in [5, 9, 13, 18, 20] {
        assert_eq!(&rows[spare], lifelines, "row {spare}");
    }
}

#[test]
fn a_fence_with_an_unreadable_frame_or_note_keeps_its_source() {
    check_fence("loop x\nA->>B: hi\nend", 80, true);
    check_fence("loop x\nA->>B: hi", 80, false);
    check_fence("A->>B: hi\nend", 80, false);
    check_fence("A->>B: hi\nelse", 80, false);
    check_fence("A->>B: hi\nnote over A,B: x", 80, true);
    check_fence("A->>B: hi\nnote over A,B,C: x", 80, false);
    check_fence("A->>B: hi\nnote over A x", 80, false);
    check_fence("participant A as Ann\nA->>A: hi", 80, true);
    check_fence("participant A-B as Ann\nA->>A: hi", 80, false);
    // The note over two is 70 cells wide and shifts the drawing from 71 cells to 72: with the
    // reply's margin 74 columns draw, 73 keep the source.
    let note = format!("A->>B: hi\nnote over A,B: {}", "n".repeat(65));
    check_fence(&note, 74, true);
    check_fence(&note, 73, false);
}

#[test]
fn a_sequence_fence_draws_up_to_300_rows_of_an_alias() {
    // An alias of N lines makes a header of N+2 rows and one lifeline row.
    let alias = |lines| format!("participant A as {}", vec!["a"; lines].join("<br>"));
    check_fence(&alias(296), 120, true);
    check_fence(&alias(297), 120, true);
    check_fence(&alias(298), 120, false);
}

#[test]
fn notes_and_self_messages_fit_up_to_300_rows() {
    // Four rows before the step, then its text and three rows.
    for prefix in ["note over A:", "A->>A:"] {
        let step = |lines| format!("{prefix} {}", vec!["x"; lines].join("<br>"));
        check_fence(&step(293), 80, true);
        check_fence(&step(294), 80, false);
    }
}

#[test]
fn numbering_and_self_messages_must_fit_the_reply_columns() {
    // At 80 columns there are 78 cells. A message between A and B takes its text
    // plus ten, including the boxes, and "1. " takes three more. A self message
    // takes the left two, the text plus two on the right and the centre itself.
    for (prefix, limit) in [("autonumber\nA->>B:", 65), ("A->>A:", 73)] {
        check_fence(&format!("{prefix} {}", "x".repeat(limit)), 80, true);
        check_fence(&format!("{prefix} {}", "x".repeat(limit + 1)), 80, false);
    }
}

#[test]
fn nested_frames_are_limited_by_steps_and_drawn_rows() {
    let nested = |depth| {
        let mut lines = vec!["participant A"];
        lines.extend(std::iter::repeat_n("loop", depth));
        lines.extend(std::iter::repeat_n("end", depth));
        lines
    };
    // Two steps per frame before layout, four rows per frame after the first four.
    assert_eq!(read(&nested(200)).unwrap().steps.len(), 400);
    assert_eq!(read(&nested(201)), None);
    check_fence(&nested(74).join("\n"), 80, true);
    check_fence(&nested(75).join("\n"), 80, false);
}

#[test]
fn only_identifiers_must_be_unique_and_notes_can_introduce_them() {
    check_fence("participant A as Ada\nactor A as Ann", 80, false);
    check_fence("participant A as Ada\nactor B as Ada", 80, true);
    check_fence("participant A as Ada\nnote over B: new", 80, true);
    check_fence("autonumber 10 2\nA->>B: ask", 80, false);
}
