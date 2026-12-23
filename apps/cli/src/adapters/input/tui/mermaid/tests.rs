//! The scan, the rewrite, its limits and what is kept (research/mermaid-fences.md, section 3).
//! Most cases supply the box of one node the reference draws for `graph LR` `A`.
//! The flowchart boundary cases use the real drawing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::text::units;
use super::*;

/// A one-node box, as the reference draws node `A`.
const BOX: [&str; 3] = ["┌───┐", "│ A │", "└───┘"];

/// A fence of [`BOX`] once drawn.
const DRAWN: &str = "```mermaid · flowchart\n┌───┐\n│ A │\n└───┘\n```";

/// The fence the projected-length rows of the traced table use: 25 units, 44 once drawn.
const FENCE: &str = "```mermaid\ngraph LR\nA\n```";

fn owned(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| (*row).to_owned()).collect()
}

/// A controlled drawing: [`BOX`] for every fence.
fn boxed(_: &[String], _: usize) -> Option<Diagram> {
    Some(Diagram {
        kind: Kind::Flowchart,
        rows: owned(&BOX),
    })
}

/// A controlled drawing of `kind` in `rows` for every fence.
fn drawing(kind: Kind, rows: &[&str]) -> impl Fn(&[String], usize) -> Option<Diagram> {
    let rows = owned(rows);
    move |_: &[String], _: usize| {
        Some(Diagram {
            kind,
            rows: rows.clone(),
        })
    }
}

#[test]
fn a_drawings_label_is_told_from_an_ordinary_row() {
    for label in [
        "mermaid",
        "mermaid · flowchart",
        "mermaid · sequence diagram",
    ] {
        assert!(is_label(label), "{label:?}");
    }
    for kind in [Kind::Flowchart, Kind::Sequence] {
        assert!(is_label(&format!("mermaid · {}", kind.name())), "{kind:?}");
    }
    for row in [
        "",
        "flowchart",
        "mermaid · ",
        "mermaid · pie",
        "mermaid flowchart",
        "mermaids",
        "An ordinary row about mermaid",
    ] {
        assert!(!is_label(row), "{row:?}");
    }
}

#[test]
fn a_closed_fence_whose_whole_info_is_mermaid_in_any_case_is_drawn() {
    for (opener, closer) in [
        ("```mermaid", "```"),
        ("```Mermaid", "```"),
        ("``` MERMAID \t", "```"),
        ("```\tmermaid", "```"),
        ("```mermaid\r", "```"),
        ("````mermaid", "````"),
        ("~~~mermaid", "~~~"),
        ("~~~ mermaid ", "~~~"),
    ] {
        let text = format!("{opener}\ngraph LR\nA\n{closer}");
        assert_eq!(rewrite(&text, 120, &boxed), DRAWN, "{opener:?}");
    }
}

#[test]
fn a_fence_closes_on_its_marker_repeated_at_least_as_often() {
    for (opener, closer) in [
        ("```mermaid", "`````"),
        ("```mermaid", "```  \t\r"),
        ("```mermaid", "   ```"),
        ("~~~mermaid", "~~~~~"),
        ("~~~~mermaid", "~~~~"),
    ] {
        let text = format!("{opener}\ngraph LR\nA\n{closer}");
        assert_eq!(rewrite(&text, 120, &boxed), DRAWN, "{closer:?}");
    }
}

#[test]
fn fences_that_do_not_qualify_stay_source() {
    for text in [
        // Four spaces, a tab, a list marker or a quote before the opener.
        "    ```mermaid\nA\n    ```",
        "\t```mermaid\nA\n```",
        "- ```mermaid\nA\n```",
        "1. ```mermaid\nA\n```",
        "> ```mermaid\nA\n```",
        // Extra info.
        "```mermaid graph\nA\n```",
        "```mermaid;\nA\n```",
        "```mermaidx\nA\n```",
        "```mer maid\nA\n```",
        // A backtick in a backtick opener's info: no opener, and its closer opens a fence.
        "```mermaid`\nA\n```",
        "```mer`maid\nA\n```",
        // A tilde opener takes backticks, but this info is not mermaid.
        "~~~mermaid`\nA\n~~~",
        // Two backticks are no fence.
        "``mermaid\nA\n``",
        // Shorter, mismatched, indented or followed closers.
        "````mermaid\nA\n```",
        "```mermaid\nA\n~~~",
        "~~~mermaid\nA\n```",
        "```mermaid\nA\n``` x",
        "```mermaid\nA\n    ```",
        // Unfinished.
        "```mermaid\nA",
        "```mermaid",
        "Before\n\n```mermaid\ngraph LR\nA\n",
    ] {
        assert_eq!(rewrite(text, 120, &boxed), text, "{text:?}");
    }
}

#[test]
fn one_fence_of_any_language_is_open_at_a_time() {
    let text = "```text\n```mermaid\nA\n```\n```";
    assert_eq!(rewrite(text, 120, &boxed), text);
    let text = "~~~\n```mermaid\nA\n```\n~~~";
    assert_eq!(rewrite(text, 120, &boxed), text);
    assert_eq!(
        rewrite("```js\nx\n```\n```mermaid\nA\n```", 120, &boxed),
        format!("```js\nx\n```\n{DRAWN}")
    );
}

#[test]
fn carriage_returns_end_the_opener_and_the_closer_and_stay_elsewhere() {
    assert_eq!(
        rewrite("Before\r\n```mermaid\r\nA\r\n```\r\nAfter\r", 120, &boxed),
        format!("Before\r\n{DRAWN}\nAfter\r")
    );
}

#[test]
fn every_line_of_the_drawing_starts_with_the_opener_indent() {
    for indent in ["", " ", "  ", "   "] {
        let text = format!(
            "Item\n\n{indent}~~~mermaid\n{indent}graph LR\n{indent}A\n{indent}~~~\n\nAfter"
        );
        let drawn = format!(
            "Item\n\n{indent}```mermaid · flowchart\n{indent}┌───┐\n{indent}│ A │\n{indent}└───┘\n\
             {indent}```\n\nAfter"
        );
        assert_eq!(rewrite(&text, 120, &boxed), drawn, "{indent:?}");
    }
    // The closer's own indent does not matter.
    assert_eq!(
        rewrite("  ```mermaid\nA\n```", 120, &boxed),
        "  ```mermaid · flowchart\n  ┌───┐\n  │ A │\n  └───┘\n  ```"
    );
}

#[test]
fn the_fence_takes_one_backtick_more_than_the_longest_run_drawn() {
    let fenced = |rows: &[&str]| {
        let rewritten = rewrite(FENCE, 120, &drawing(Kind::Flowchart, rows));
        let lines: Vec<String> = rewritten.split('\n').map(str::to_owned).collect();
        (lines[0].clone(), lines.last().unwrap().clone())
    };
    let ticks = |n: usize| ("`".repeat(n) + "mermaid · flowchart", "`".repeat(n));
    assert_eq!(fenced(&["a"]), ticks(3));
    assert_eq!(fenced(&["a`b"]), ticks(3));
    assert_eq!(fenced(&["``"]), ticks(3));
    assert_eq!(fenced(&["a```b"]), ticks(4));
    assert_eq!(fenced(&["`", "x ```` y ``"]), ticks(5));
}

#[test]
fn the_label_names_the_kind() {
    assert_eq!(
        rewrite(
            "```mermaid\nsequenceDiagram\n```",
            120,
            &drawing(Kind::Sequence, &["│"])
        ),
        "```mermaid · sequence diagram\n│\n```"
    );
}

#[test]
fn a_declined_fence_between_two_drawn_ones_keeps_its_place() {
    let text =
        "Before\n\n```mermaid\ngraph LR\nA\n```\n\nBetween\n\n```mermaid\npie\n\"one\" : 1\n\
                ```\n\nThen\n\n~~~mermaid\nsequenceDiagram\nA->>B: hi\n~~~\n\nAfter";
    let draw = |statements: &[String], _: usize| match statements[0].as_str() {
        "pie" => None,
        "sequenceDiagram" => Some(Diagram {
            kind: Kind::Sequence,
            rows: owned(&["seq"]),
        }),
        _ => boxed(statements, 0),
    };
    assert_eq!(
        rewrite(text, 120, &draw),
        format!(
            "Before\n\n{DRAWN}\n\nBetween\n\n```mermaid\npie\n\"one\" : 1\n```\n\nThen\n\n\
             ```mermaid · sequence diagram\nseq\n```\n\nAfter"
        )
    );
}

/// The cells each drawing is offered, in order.
fn offered(texts: &[&str], columns: usize) -> Vec<usize> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let record = {
        let seen = Rc::clone(&seen);
        move |_: &[String], cells: usize| {
            seen.borrow_mut().push(cells);
            None
        }
    };
    for text in texts {
        assert_eq!(rewrite(text, columns, &record), *text);
    }
    let seen = seen.borrow().clone();
    seen
}

#[test]
fn a_drawing_is_offered_the_columns_less_the_margin_and_the_indent() {
    let fences = [
        "```mermaid\nA\n```",
        " ```mermaid\nA\n```",
        "   ```mermaid\nA\n   ```",
    ];
    assert_eq!(offered(&fences, 120), [118, 117, 115]);
    assert_eq!(offered(&fences, 80), [78, 77, 75]);
    // No minimum: what is left may be nothing.
    assert_eq!(offered(&fences, 3), [1, 0, 0]);
    assert_eq!(offered(&fences, 0), [0, 0, 0]);
}

#[test]
fn a_drawing_fits_its_exact_room_and_one_cell_less_keeps_the_source() {
    // A drawing as wide as its rows needs their five cells.
    let fit = |statements: &[String], cells: usize| {
        if cells >= 5 {
            boxed(statements, cells)
        } else {
            None
        }
    };
    let text = "Item\n\n  ```mermaid\n  A\n  ```\n\nAfter";
    assert_eq!(
        rewrite(text, 9, &fit),
        "Item\n\n  ```mermaid · flowchart\n  ┌───┐\n  │ A │\n  └───┘\n  ```\n\nAfter"
    );
    // The whole original fence stays, nothing clipped and no error row.
    assert_eq!(rewrite(text, 8, &fit), text);
}

#[test]
fn only_body_lines_that_start_with_the_exact_indent_lose_it() {
    // "graph LR", the node line and "B" (its indent removed): 13 units and the padding.
    let text = |node: &str, padding: usize| {
        format!(
            "  ```mermaid\n  graph LR\n{node}{}\n  B\n  ```",
            " ".repeat(padding)
        )
    };
    // One space is not the indent: " A" keeps it and the body is 20,001 units.
    let kept = text(" A", 19_988);
    assert_eq!(rewrite(&kept, 120, &boxed), kept);
    // "  A" loses the indent: 20,000 units, drawn.
    let drawn = text("  A", 19_988);
    assert!(rewrite(&drawn, 120, &boxed).starts_with("  ```mermaid · flowchart\n"));
}

/// A `graph LR` `A` fence whose body is `units` units long, padded with spaces after `A`.
fn padded(units: usize) -> String {
    format!("```mermaid\ngraph LR\nA{}\n```", " ".repeat(units - 10))
}

#[test]
fn a_flowchart_keeps_its_whole_fence_when_it_cannot_draw() {
    let fence = |body: &str| format!("Before\n```mermaid\n{body}\n```\nAfter");
    let path = fence("graph LR\nA --> B");
    assert!(rewrite(&path, 15, &diagram).contains("│ A ├──▶│ B │"));
    assert_eq!(rewrite(&path, 14, &diagram), path);
    for body in [
        "",
        "graph",
        "graph LR\nA --> B\nstyle A fill:red",
        "graph LR\nidentifier1234567[x]",
    ] {
        let source = fence(body);
        assert_eq!(rewrite(&source, 80, &diagram), source);
    }
    // The label and both borders count toward height. The fence and kind label do not.
    let tall = |lines| fence(&format!("graph\nA[{}]", vec!["a"; lines].join("<br>")));
    assert_eq!(rewrite(&tall(298), 80, &diagram).lines().count(), 304);
    let over = tall(299);
    assert_eq!(rewrite(&over, 80, &diagram), over);
    let at_limit = format!("{}\n{FENCE}", "p".repeat(59_955));
    let reply = rewrite(&at_limit, 80, &diagram);
    assert!(reply.ends_with(DRAWN));
    assert_eq!(units(&reply), 60_000);
    let over = format!("p{at_limit}");
    assert_eq!(rewrite(&over, 80, &diagram), over);
}

#[test]
fn flowchart_statements_and_bracket_depth_share_the_body_limit() {
    // Section 3 gives neither a statement count nor a bracket depth cap of its own.
    let repeated = format!("graph LR;{}A", "A;".repeat(9_995));
    let nested = format!("graph LR;A[x{};{}]", "(".repeat(9_993), ")".repeat(9_993));
    for body in [repeated, nested] {
        assert_eq!(units(&body), 20_000);
        assert!(render(&body, 20_000, &diagram).is_some());
        assert!(render(&format!("{body} "), 20_000, &diagram).is_none());
        let over = format!("```mermaid\n{body} \n```");
        assert_eq!(rewrite(&over, 20_002, &diagram), over);
    }
}

#[test]
fn a_body_of_at_most_20000_units_is_drawn() {
    assert_eq!(rewrite(&padded(19_999), 120, &boxed), DRAWN);
    assert_eq!(rewrite(&padded(20_000), 120, &boxed), DRAWN);
    let over = padded(20_001);
    assert_eq!(rewrite(&over, 120, &boxed), over);
    // A supplementary character is two units: 20,001 units in 20,000 characters.
    let wide = |spaces: usize| format!("```mermaid\ngraph LR\nA{}𝔸\n```", " ".repeat(spaces));
    assert_eq!(rewrite(&wide(19_988), 120, &boxed), DRAWN);
    assert_eq!(rewrite(&wide(19_989), 120, &boxed), wide(19_989));
}

#[test]
fn a_drawing_of_at_most_300_rows_is_drawn() {
    for (lines, drawn) in [(296, true), (297, true), (298, false)] {
        let label = vec!["a"; lines].join("<br>");
        let fence = format!("```mermaid\nsequenceDiagram\nparticipant A as {label}\n```");
        let draw = |statements: &[String], _: usize| {
            let label = statements[1].strip_prefix("participant A as ").unwrap();
            // The participant box adds two borders and the diagram one lifeline row.
            let rows = text::label(label).len() + 3;
            Some(Diagram {
                kind: Kind::Sequence,
                rows: vec!["│".to_owned(); rows],
            })
        };
        let rewritten = rewrite(&fence, 120, &draw);
        match drawn {
            true => assert_eq!(rewritten.split('\n').count(), lines + 5, "{lines}"),
            false => assert_eq!(rewritten, fence, "{lines}"),
        }
    }
}

#[test]
fn a_reply_may_grow_to_60000_units() {
    for (paragraph, drawn) in [(59_954, true), (59_955, true), (59_956, false)] {
        let text = format!("{}\n{FENCE}", "p".repeat(paragraph));
        let rewritten = rewrite(&text, 120, &boxed);
        if drawn {
            assert_eq!(rewritten, format!("{}\n{DRAWN}", "p".repeat(paragraph)));
            assert_eq!(units(&rewritten), paragraph + 45);
        } else {
            assert_eq!(rewritten, text);
            assert_eq!(units(&text), 59_982);
        }
    }
    // Supplementary characters count two units each.
    let text = |pairs: usize| format!("{}\n{FENCE}", "𝔸".repeat(pairs));
    assert!(rewrite(&text(29_977), 120, &boxed).ends_with(DRAWN));
    assert_eq!(rewrite(&text(29_978), 120, &boxed), text(29_978));
}

#[test]
fn of_two_increases_only_the_one_that_fits_is_drawn() {
    // 59,929 + 52 units; the first drawing makes 60,000, the second would make 60,019.
    let text = format!("{}\n{FENCE}\n{FENCE}", "p".repeat(59_929));
    assert_eq!(
        rewrite(&text, 120, &boxed),
        format!("{}\n{DRAWN}\n{FENCE}", "p".repeat(59_929))
    );
}

#[test]
fn an_equal_or_shorter_drawing_is_drawn_above_the_limit() {
    // A body padded by 19 spaces is as long as its drawing, by 20 one unit longer.
    for padding in [19, 20] {
        let fence = format!("```mermaid\ngraph LR\nA{}\n```", " ".repeat(padding));
        let text = format!("{}\n{fence}", "p".repeat(70_000));
        assert_eq!(
            rewrite(&text, 120, &boxed),
            format!("{}\n{DRAWN}", "p".repeat(70_000)),
            "{padding}"
        );
    }
}

#[test]
fn a_shorter_drawing_makes_room_for_a_later_increase() {
    // The first fence shrinks by 11 units once drawn, the second grows by 19.
    let shrinking = format!("```mermaid\ngraph LR\nS{}\n```", " ".repeat(30));
    let text = format!("{}\n{shrinking}\n{FENCE}", "p".repeat(59_910));
    assert_eq!(units(&text), 59_992);
    assert_eq!(
        rewrite(&text, 120, &boxed),
        format!("{}\n{DRAWN}\n{DRAWN}", "p".repeat(59_910))
    );
    // Without that room the increase keeps its source.
    let declining_s = |statements: &[String], cells: usize| match statements[1].as_str() {
        "S" => None,
        _ => boxed(statements, cells),
    };
    assert_eq!(rewrite(&text, 120, &declining_s), text);
}

#[test]
fn statements_split_at_semicolons_outside_quotes_and_brackets() {
    let split = |body: &str| statements(body).unwrap();
    assert_eq!(
        split("graph LR\nA --> B; B --> C"),
        ["graph LR", "A --> B", "B --> C"]
    );
    assert_eq!(split("A[\"x;y\"] --> B;C"), ["A[\"x;y\"] --> B", "C"]);
    assert_eq!(
        split("A[(x;y)] --> B; C{a;b}"),
        ["A[(x;y)] --> B", "C{a;b}"]
    );
    // A quote toggles, with no escape.
    assert_eq!(split("A\"x\\\";y\";z"), ["A\"x\\\"", "y\";z"]);
    // A closer never takes the depth below zero, and any closer closes any opener.
    assert_eq!(split("A]; B"), ["A]", "B"]);
    assert_eq!(split("A)) (x;y)"), ["A)) (x;y)"]);
    assert_eq!(split("[x);y"), ["[x)", "y"]);
    // Quotes and depth start again on each line.
    assert_eq!(split("A[x\ny;z"), ["A[x", "y", "z"]);
    assert_eq!(split("A\"x\ny;z"), ["A\"x", "y", "z"]);
    // Parts are trimmed and empty ones dropped.
    assert_eq!(split(";;  A ;; B;\n\n  \n;"), ["A", "B"]);
    assert!(split("").is_empty());
}

#[test]
fn a_comment_line_fails_the_fence_and_a_bare_double_percent_is_skipped() {
    assert_eq!(
        statements("graph LR\n%%\n  %%\t\nA"),
        Some(owned(&["graph LR", "A"]))
    );
    assert_eq!(statements("graph LR\n%% note\nA"), None);
    assert_eq!(statements("graph LR\n  %%%\nA"), None);
    assert_eq!(statements("%%{init: {}}%%\ngraph LR"), None);
    // Later on a line, %% is text.
    assert_eq!(statements("A %% x"), Some(owned(&["A %% x"])));
    assert_eq!(statements("A;%% x"), Some(owned(&["A", "%% x"])));
}

#[test]
fn only_the_exact_header_sequence_diagram_goes_to_the_sequence_diagram() {
    assert_eq!(
        kind(&owned(&["sequenceDiagram", "A->>B: hi"])),
        Kind::Sequence
    );
    assert_eq!(
        kind(&statements("  sequenceDiagram ;A->>B: hi").unwrap()),
        Kind::Sequence
    );
    for header in [
        "sequencediagram",
        "SequenceDiagram",
        "sequenceDiagram TD",
        "graph LR",
        "pie",
    ] {
        assert_eq!(kind(&owned(&[header])), Kind::Flowchart, "{header}");
    }
    assert_eq!(kind(&[]), Kind::Flowchart);
}

#[test]
fn empty_and_unknown_kinds_decline() {
    for body in [
        "",
        "%%",
        "\n;\n",
        "pie\n\"one\" : 1",
        "gantt\ntitle x",
        "classDiagram",
    ] {
        assert_eq!(render(body, 118, &diagram), None, "{body:?}");
    }
}

#[test]
fn a_statement_of_undefined_width_fails_the_fence() {
    for body in [
        "graph LR\nA\u{378}",
        "graph LR\nA[\u{e000}]",
        "graph LR\n\u{1f6d8}",
        "graph LR\nA\u{489}",
    ] {
        assert_eq!(render(body, 118, &boxed), None, "{body:?}");
    }
    for body in [
        "graph LR\nA\u{301}",
        "graph LR\nA[中]",
        "graph LR\nA[\u{200b}]",
    ] {
        assert!(render(body, 118, &boxed).is_some(), "{body:?}");
    }
}

#[test]
fn only_a_reply_with_a_mermaid_opener_line_is_looked_at() {
    for text in [
        "```mermaid",
        "x\n   ~~~~ MerMaid \t",
        "x\r```mermaid\r",
        "a\u{2028}```mermaid",
        "```mermaid\nnot closed",
    ] {
        assert!(mentions_mermaid(text), "{text:?}");
    }
    for text in [
        "    ```mermaid",
        "```mermaid x",
        "``mermaid",
        "- ```mermaid",
        "mermaid",
        "```js\nx\n```",
    ] {
        assert!(!mentions_mermaid(text), "{text:?}");
    }
}

#[test]
fn a_kept_result_is_found_by_its_whole_key() {
    let mut kept = Kept::default();
    kept.keep("120\nx".into(), "y".into());
    assert_eq!(kept.get("120\nx"), Some("y"));
    assert_eq!(kept.get("80\nx"), None);
    assert_eq!(kept.get("120\nx "), None);
}

#[test]
fn the_oldest_entries_go_past_32() {
    let mut kept = Kept::default();
    for n in 0..32 {
        kept.keep(format!("k{n}"), "r".into());
    }
    assert_eq!(kept.get("k0"), Some("r"));
    kept.keep("k32".into(), "r".into());
    assert_eq!(kept.get("k0"), None);
    assert_eq!(kept.get("k1"), Some("r"));
    assert_eq!(kept.get("k32"), Some("r"));
}

#[test]
fn keeping_a_key_again_makes_it_the_newest() {
    let mut kept = Kept::default();
    for n in 0..32 {
        kept.keep(format!("k{n}"), "r".into());
    }
    kept.keep("k0".into(), "s".into());
    kept.keep("k32".into(), "r".into());
    assert_eq!(kept.get("k0"), Some("s"));
    assert_eq!(kept.get("k1"), None);
}

#[test]
fn a_hit_on_a_declined_reply_refreshes_it_before_eviction() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&calls);
    controlled(
        move |_, cells| {
            seen.borrow_mut().push(cells);
            None
        },
        || {
            for columns in 80..112 {
                shown(FENCE, Some(columns));
            }
            calls.borrow_mut().clear();
            for columns in [80, 112, 80, 81] {
                shown(FENCE, Some(columns));
            }
            // The hit at 80 leaves 81 oldest. Only 112 and the evicted 81 draw again.
            assert_eq!(*calls.borrow(), [110, 79]);
        },
    );
}

#[test]
fn the_oldest_entries_go_past_250000_units() {
    let mut kept = Kept::default();
    for n in 0..5 {
        let key = format!("k{n}");
        let result = "r".repeat(50_000 - units(&key));
        kept.keep(key, result);
    }
    assert!(kept.get("k0").is_some());
    kept.keep("x".into(), String::new());
    assert_eq!(kept.get("k0"), None);
    assert!(kept.get("k1").is_some());
    assert_eq!(kept.get("x"), Some(""));
}

#[test]
fn a_key_and_result_above_50000_units_are_not_kept() {
    let mut kept = Kept::default();
    kept.keep("k".into(), "r".repeat(49_999));
    assert!(kept.get("k").is_some());
    // The entry it would replace goes too.
    kept.keep("k".into(), "r".repeat(50_000));
    assert_eq!(kept.get("k"), None);
    kept.keep("j".into(), "𝔸".repeat(24_999) + "r");
    assert!(kept.get("j").is_some());
    kept.keep("i".into(), "𝔸".repeat(25_000));
    assert_eq!(kept.get("i"), None);
}

/// How many entries this thread keeps.
fn kept_entries() -> usize {
    KEPT.with_borrow(|kept| kept.entries.len())
}

#[test]
fn a_reply_is_rewritten_once_per_columns_and_kept_when_it_declines() {
    let calls = Rc::new(Cell::new(0));
    let draw = {
        let calls = Rc::clone(&calls);
        move |statements: &[String], cells: usize| {
            calls.set(calls.get() + 1);
            match statements[0].as_str() {
                "pie" => None,
                _ => boxed(statements, cells),
            }
        }
    };
    controlled(draw, || {
        let fence = "```mermaid\ngraph LR\nA\n```";
        assert_eq!(shown(fence, Some(120)), DRAWN);
        assert_eq!(shown(fence, Some(120)), DRAWN);
        assert_eq!(calls.get(), 1);
        assert_eq!(shown(fence, Some(80)), DRAWN);
        assert_eq!(calls.get(), 2);
        // Unknown columns are 80: the same key.
        assert_eq!(shown(fence, None), DRAWN);
        assert_eq!(calls.get(), 2);
        let declined = "```mermaid\npie\n```";
        assert!(matches!(shown(declined, Some(120)), Cow::Borrowed(text) if text == declined));
        assert_eq!(shown(declined, Some(120)), declined);
        assert_eq!(calls.get(), 3);
        assert_eq!(kept_entries(), 3);
        // A reply without a Mermaid opener is neither drawn nor kept.
        assert_eq!(shown("```js\nx\n```", Some(120)), "```js\nx\n```");
        assert_eq!(kept_entries(), 3);
        assert_eq!(calls.get(), 3);
    });
    assert_eq!(kept_entries(), 0);
}

#[test]
fn unknown_columns_are_80_and_zero_stays_zero() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let record = {
        let seen = Rc::clone(&seen);
        move |_: &[String], cells: usize| {
            seen.borrow_mut().push(cells);
            None
        }
    };
    controlled(record, || {
        shown("```mermaid\nA\n```", None);
        shown("```mermaid\nB\n```", Some(0));
        shown("  ```mermaid\nC\n  ```", None);
        shown("```mermaid\nD\n```", Some(1));
    });
    assert_eq!(*seen.borrow(), [78, 0, 76, 0]);
}

// Ticket 96, AC5 (R83, R86): the traced refusals and limits of section 3 again, with the real
// kinds through `shown` (`Ke`, `Fe`, `xe`): each limit at its value and one past it, with the
// table's own bodies. These are unit results, not AS2 proof.

/// `text` as the terminal shows it at `columns`, drawn by the real kinds.
fn real(text: &str, columns: Option<usize>) -> String {
    shown(text, columns).into_owned()
}

/// A reply of `fence` between two paragraphs.
fn between(fence: &str) -> String {
    format!("Before\n\n{fence}\n\nAfter")
}

#[test]
fn unfinished_and_unqualified_fences_of_a_drawable_flowchart_keep_their_source() {
    // Well fenced, the body draws.
    let fenced = between("```mermaid\ngraph LR\nA\n```");
    assert_eq!(real(&fenced, Some(120)), between(DRAWN));
    // Ticket 90's fences that do not qualify, around the same body.
    for (opener, closer) in [
        ("    ```mermaid", "    ```"),
        ("\t```mermaid", "```"),
        ("- ```mermaid", "```"),
        ("1. ```mermaid", "```"),
        ("> ```mermaid", "```"),
        ("```mermaid graph", "```"),
        ("```mermaid;", "```"),
        ("```mermaidx", "```"),
        ("```mer maid", "```"),
        ("```mermaid`", "```"),
        ("```mer`maid", "```"),
        ("~~~mermaid`", "~~~"),
        ("``mermaid", "``"),
        ("````mermaid", "```"),
        ("```mermaid", "~~~"),
        ("~~~mermaid", "```"),
        ("```mermaid", "``` x"),
        ("```mermaid", "    ```"),
    ] {
        let text = between(&format!("{opener}\ngraph LR\nA\n{closer}"));
        assert_eq!(real(&text, Some(120)), text, "{opener:?} {closer:?}");
    }
    // Ticket 90's unfinished inputs, with a drawable body.
    for text in [
        "```mermaid\ngraph LR\nA",
        "```mermaid",
        "Before\n\n```mermaid\ngraph LR\nA\n",
        "```mermaid\ngraph LR\nA\n``",
    ] {
        assert_eq!(real(text, Some(120)), text, "{text:?}");
    }
    // An unfinished fence after a drawn one leaves the drawing and stays as it was.
    let text = format!("{FENCE}\n\n```mermaid\ngraph LR\nA\n");
    assert_eq!(
        real(&text, Some(120)),
        format!("{DRAWN}\n\n```mermaid\ngraph LR\nA\n")
    );
}

#[test]
fn an_opener_takes_at_most_three_spaces_and_at_least_three_marks() {
    for indent in ["", " ", "  ", "   "] {
        let fence = format!("{indent}```mermaid\n{indent}graph LR\n{indent}A\n{indent}```");
        let drawn = format!(
            "{indent}```mermaid · flowchart\n{indent}┌───┐\n{indent}│ A │\n{indent}└───┘\n\
             {indent}```"
        );
        assert_eq!(real(&fence, Some(120)), drawn, "{indent:?}");
    }
    let four = "    ```mermaid\n    graph LR\n    A\n    ```";
    assert_eq!(real(four, Some(120)), four);
    for (three, two) in [("```", "``"), ("~~~", "~~")] {
        let fence = |marks: &str| format!("{marks}mermaid\ngraph LR\nA\n{marks}");
        assert_eq!(real(&fence(three), Some(120)), DRAWN, "{three}");
        assert_eq!(real(&fence(two), Some(120)), fence(two), "{two}");
    }
}

#[test]
fn a_closer_repeats_the_opening_marks_at_least_and_takes_at_most_three_spaces() {
    let fence = |opener: &str, closer: &str| format!("{opener}mermaid\ngraph LR\nA\n{closer}");
    for (marks, fewer) in [("````", "```"), ("~~~~", "~~~")] {
        assert_eq!(real(&fence(marks, marks), Some(120)), DRAWN, "{marks}");
        let short = fence(marks, fewer);
        assert_eq!(real(&short, Some(120)), short, "{fewer}");
    }
    assert_eq!(real(&fence("```", "   ```"), Some(120)), DRAWN);
    let deep = fence("```", "    ```");
    assert_eq!(real(&deep, Some(120)), deep);
}

#[test]
fn the_real_box_fits_the_columns_less_the_margin_and_the_indent() {
    // The box of `A` is five cells: it draws at 7 columns, and at 10 under three spaces.
    assert_eq!(real(FENCE, Some(7)), DRAWN);
    assert_eq!(real(FENCE, Some(6)), FENCE);
    let indented = "   ```mermaid\n   graph LR\n   A\n   ```";
    assert!(real(indented, Some(10)).starts_with("   ```mermaid · flowchart\n"));
    assert_eq!(real(indented, Some(9)), indented);
    // Zero columns stay zero.
    assert_eq!(real(FENCE, Some(0)), FENCE);
}

#[test]
fn unknown_columns_fit_a_drawing_of_78_cells_and_not_79() {
    // `edge` and `over` of the 80-column recordings: a box of 70 or 71 cells, three between and
    // the five of `B`.
    let fence = |zs: usize| format!("```mermaid\ngraph LR\nA[{}] --> B\n```", "Z".repeat(zs));
    let drawn = real(&fence(66), None);
    let rows: Vec<&str> = drawn.split('\n').collect();
    assert_eq!(rows[0], "```mermaid · flowchart");
    assert_eq!(text::width(rows[1]), 78);
    assert_eq!(real(&fence(67), None), fence(67));
    assert_eq!(real(&fence(67), Some(81)).split('\n').count(), 5);

    // The message plus its reservations and the two boxes take ten extra cells.
    let sequence = |n| format!("```mermaid\nsequenceDiagram\nA->>B: {}\n```", "x".repeat(n));
    assert!(real(&sequence(68), None).starts_with("```mermaid · sequence diagram\n"));
    assert_eq!(real(&sequence(69), None), sequence(69));
    assert_ne!(real(&sequence(69), Some(81)), sequence(69));
    assert_eq!(real(&sequence(68), Some(0)), sequence(68));
}

#[test]
fn the_real_flowchart_draws_a_body_of_20000_units_and_not_20001() {
    for (body, drawn) in [(19_999, true), (20_000, true), (20_001, false)] {
        let fence = padded(body);
        let expected = if drawn { DRAWN } else { fence.as_str() };
        assert_eq!(real(&fence, Some(120)), expected, "{body}");
    }
}

#[test]
fn the_real_sequence_diagram_draws_300_rows_and_not_301() {
    // A header of N lines and its two borders, then one lifeline row.
    for (lines, rows) in [(296, Some(299)), (297, Some(300)), (298, None)] {
        let label = vec!["a"; lines].join("<br>");
        let fence = format!("```mermaid\nsequenceDiagram\nparticipant A as {label}\n```");
        let shown = real(&fence, Some(120));
        match rows {
            Some(rows) => {
                let drawn: Vec<&str> = shown.split('\n').collect();
                assert_eq!(drawn[0], "```mermaid · sequence diagram", "{lines}");
                assert_eq!(drawn.len(), rows + 2, "{lines}");
                assert_eq!(drawn[rows + 1], "```", "{lines}");
            }
            None => assert_eq!(shown, fence, "{lines}"),
        }
    }
}

#[test]
fn the_real_drawing_may_grow_a_reply_to_60000_units_and_not_60001() {
    for (paragraph, drawn) in [(59_954, true), (59_955, true), (59_956, false)] {
        let text = format!("{}\n{FENCE}", "p".repeat(paragraph));
        let shown = real(&text, Some(120));
        if drawn {
            assert_eq!(shown, format!("{}\n{DRAWN}", "p".repeat(paragraph)));
            assert_eq!(units(&shown), paragraph + 45);
        } else {
            assert_eq!(shown, text);
            assert_eq!(units(&text), 59_982);
        }
    }
}

#[test]
fn the_real_drawings_spend_the_growth_in_order_and_shrinking_ones_always_draw() {
    // Of two increases only the first fits: 60,000 units, the second would make 60,019.
    let text = format!("{}\n{FENCE}\n{FENCE}", "p".repeat(59_929));
    assert_eq!(
        real(&text, Some(120)),
        format!("{}\n{DRAWN}\n{FENCE}", "p".repeat(59_929))
    );
    // As long as its drawing (19 spaces) or one unit longer (20), a fence draws past the limit.
    for padding in [19, 20] {
        let fence = format!("```mermaid\ngraph LR\nA{}\n```", " ".repeat(padding));
        let text = format!("{}\n{fence}", "p".repeat(70_000));
        assert_eq!(
            real(&text, Some(120)),
            format!("{}\n{DRAWN}", "p".repeat(70_000)),
            "{padding}"
        );
    }
    // The drawing of `S` is 11 units shorter than its fence, which leaves room for `A`'s 19.
    let shrinking = format!("```mermaid\ngraph LR\nS{}\n```", " ".repeat(30));
    let text = format!("{}\n{shrinking}\n{FENCE}", "p".repeat(59_910));
    assert_eq!(units(&text), 59_992);
    let s = DRAWN.replace("│ A │", "│ S │");
    assert_eq!(
        real(&text, Some(120)),
        format!("{}\n{s}\n{DRAWN}", "p".repeat(59_910))
    );
}

#[test]
fn the_real_drawing_is_fenced_in_one_backtick_more_than_its_longest_run() {
    let fenced = |label: &str| {
        let shown = real(&format!("```mermaid\ngraph LR\nA[{label}]\n```"), Some(120));
        let lines: Vec<String> = shown.split('\n').map(str::to_owned).collect();
        (lines[0].clone(), lines.last().unwrap().clone())
    };
    let ticks = |n: usize| ("`".repeat(n) + "mermaid · flowchart", "`".repeat(n));
    assert_eq!(fenced("x``y"), ticks(3));
    assert_eq!(fenced("x```y"), ticks(4));
    assert_eq!(fenced("````"), ticks(5));
}

#[test]
fn the_real_kinds_refuse_what_section_3_refuses_with_no_error_row() {
    for body in [
        // The recorded `malformed`, `unsupported` and `verify` bodies.
        "graph TD\nA -->",
        "pie\n\"one\" : 1",
        "end",
        // A comment line, an empty or unknown kind, a header that is not exact.
        "graph LR\n%% note\nA",
        "%%{init: {}}%%\ngraph LR\nA",
        "",
        "%%",
        "gantt\ntitle x",
        "sequencediagram\nA->>B: hi",
        "SequenceDiagram\nA->>B: hi",
        // A statement of undefined width.
        "graph LR\nA[\u{e000}]",
        "sequenceDiagram\nA->>B: \u{378}",
    ] {
        let text = between(&format!("```mermaid\n{body}\n```"));
        for columns in [None, Some(80), Some(120)] {
            assert_eq!(real(&text, columns), text, "{body:?} at {columns:?}");
        }
    }
    // A bare `%%` is skipped, and the exact header goes to the sequence diagram.
    assert_eq!(real("```mermaid\ngraph LR\n%%\nA\n```", Some(120)), DRAWN);
    assert!(
        real("```mermaid\nsequenceDiagram\nA->>B: hi\n```", Some(120))
            .starts_with("```mermaid · sequence diagram\n")
    );
}

#[test]
fn a_refusal_between_two_drawings_leaves_both_drawn_and_itself_whole() {
    let malformed = "```mermaid\ngraph TD\nA -->\n```";
    let sequence = "```mermaid\nsequenceDiagram\nA->>B: hi\n```";
    let text = format!("{FENCE}\n\nThen\n\n{malformed}\n\nAnd\n\n{FENCE}\n\n{sequence}");
    let shown = real(&text, Some(120));
    let drawn = format!("{DRAWN}\n\nThen\n\n{malformed}\n\nAnd\n\n{DRAWN}\n\n");
    assert!(shown.starts_with(&drawn), "{shown}");
    assert!(shown[drawn.len()..].starts_with("```mermaid · sequence diagram\n"));
    // The refusal first, then a drawing.
    let text = format!("{malformed}\n{FENCE}");
    assert_eq!(real(&text, Some(120)), format!("{malformed}\n{DRAWN}"));
}

/// A fixed-seed source of choices for the generated replies (xorshift32).
struct Pick(u32);

impl Pick {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % limit
    }

    fn one<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const WORDS: [&str; 12] = [
    "Before",
    "text",
    "中文",
    "🌙",
    "e\u{301}",
    "`code`",
    "~~",
    "mermaid",
    "**bold**",
    "A --> B",
    "x\r",
    "| a | b |",
];

const LABELS: [&str; 9] = [
    "x",
    "中",
    "a中b",
    "e\u{301}",
    "🌙",
    "top<br>bottom",
    "long label",
    "\"semi;colon\"",
    "x``y",
];

/// A flowchart's statements, readable or not.
fn generated_flowchart(pick: &mut Pick) -> Vec<String> {
    let kind = pick.one(&["graph", "flowchart"]);
    let direction = pick.one(&["TD", "TB", "BT", "LR", "RL", ""]);
    let mut lines = vec![format!("{kind} {direction}").trim_end().to_owned()];
    if pick.below(3) == 0 {
        // A path of distinct nodes, which reads.
        let count = 2 + pick.below(5);
        let path: Vec<String> = ["A", "B", "C", "D", "E", "F"][..count]
            .iter()
            .map(|id| format!("{id}[{}]", pick.one(&LABELS)))
            .collect();
        lines.push(path.join(" --> "));
        return lines;
    }
    let shapes = [
        ("[", "]"),
        ("(", ")"),
        ("{", "}"),
        ("((", "))"),
        ("([", "])"),
        ("[[", "]]"),
        ("{{", "}}"),
        ("[(", ")]"),
    ];
    let node = |pick: &mut Pick| {
        let id = pick.one(&["A", "B", "C", "D", "E", "F"]);
        match pick.below(3) {
            0 => {
                let (open, close) = shapes[pick.below(shapes.len())];
                format!("{id}{open}{}{close}", pick.one(&LABELS))
            }
            _ => id.to_owned(),
        }
    };
    let arrows = [
        "-->",
        "-->",
        "-->",
        "---",
        "-.->",
        "==>",
        "-->|yes|",
        "-- no -->",
        "<-->",
        "--x",
    ];
    for _ in 0..1 + pick.below(8) {
        let line = match pick.below(7) {
            0 => node(pick),
            1 => {
                let group = pick.one(&["One", "g1[Two]", "x y"]);
                lines.push(format!("subgraph {group}"));
                let inner = node(pick);
                lines.push(inner);
                "end".to_owned()
            }
            2 => format!("{} & {} --> {}", node(pick), node(pick), node(pick)),
            3 => format!("{} --> {} --> {}", node(pick), node(pick), node(pick)),
            _ => {
                let from = node(pick);
                let arrow = pick.one(&arrows);
                format!("{from} {arrow} {}", node(pick))
            }
        };
        lines.push(line);
    }
    if pick.below(4) == 0 {
        let joined = lines.split_off(1).join("; ");
        lines.push(joined);
    }
    lines
}

/// A sequence diagram's statements, readable or not.
fn generated_sequence(pick: &mut Pick) -> Vec<String> {
    let mut lines = vec!["sequenceDiagram".to_owned()];
    let people = ["A", "B", "C", "Ada"];
    if pick.below(3) == 0 {
        lines.push("autonumber".to_owned());
    }
    for _ in 0..pick.below(3) {
        let kind = pick.one(&["participant", "actor"]);
        let who = pick.one(&people);
        lines.push(format!("{kind} {who} as {}", pick.one(&LABELS)));
    }
    let operators = ["->>", "-->>", "->", "-->", "-x", "--x", "-)", "--)"];
    for _ in 0..1 + pick.below(8) {
        let (from, to) = (pick.one(&people), pick.one(&people));
        let operator = pick.one(&operators);
        let message = format!("{from}{operator}{to}: {}", pick.one(&LABELS));
        match pick.below(7) {
            0 => {
                let place = pick.one(&["over", "left of", "right of"]);
                let second = match pick.below(2) {
                    0 => format!(",{to}"),
                    _ => String::new(),
                };
                lines.push(format!(
                    "Note {place} {from}{second}: {}",
                    pick.one(&LABELS)
                ));
            }
            1 => {
                let frame = pick.one(&["loop", "alt", "opt", "par", "critical", "break"]);
                lines.push(format!("{frame} x"));
                lines.push(message);
                if pick.below(3) == 0 {
                    lines.push("else y".to_owned());
                    lines.push(format!("{to}-->>{from}: back"));
                }
                if pick.below(6) != 0 {
                    lines.push("end".to_owned());
                }
            }
            2 => lines.push(format!("activate {from}")),
            _ => lines.push(message),
        }
    }
    lines
}

/// A fence of any kind at `indent`, sometimes ill formed or left open, as its lines.
fn generated_fence(pick: &mut Pick, indent: &str) -> Vec<String> {
    let marks = pick.one(&["```", "```", "````", "~~~", "~~~~", "``"]);
    let info = pick.one(&[
        "mermaid",
        "mermaid",
        "mermaid",
        "Mermaid",
        " MERMAID \t",
        "mermaid x",
        "js",
        "",
        "txt",
    ]);
    let body = match pick.below(8) {
        0..=2 => generated_flowchart(pick),
        3..=4 => generated_sequence(pick),
        5 => vec!["pie".to_owned(), "\"one\" : 1".to_owned()],
        _ => vec![pick
            .one(&[
                "end",
                "graph TD",
                "A -->",
                "%% note",
                "%%",
                "classDiagram",
                "subgraph x",
                "中文 🌙",
                "```",
                "~~~",
            ])
            .to_owned()],
    };
    let mut lines = vec![format!("{indent}{marks}{info}")];
    for line in body {
        let lead = match pick.below(8) {
            0 => "",
            _ => indent,
        };
        lines.push(format!("{lead}{line}"));
    }
    let other = match marks.starts_with('`') {
        true => "~~~",
        false => "```",
    };
    match pick.below(12) {
        0 => {}
        1 => lines.push(format!("{indent}{}", &marks[1..])),
        2 => lines.push(format!("{indent}{other}")),
        3 => lines.push(format!("    {marks}")),
        _ => lines.push(format!("{indent}{marks}")),
    }
    lines
}

/// A reply of paragraphs and fences of both kinds, in lists and quotes too.
fn generated_reply(pick: &mut Pick) -> String {
    let mut reply = String::new();
    for at in 0..2 + pick.below(7) {
        if at > 0 {
            reply.push_str(pick.one(&["\n\n", "\n\n", "\n"]));
        }
        let part = match pick.below(8) {
            0..=1 => (0..1 + pick.below(6))
                .map(|_| pick.one(&WORDS))
                .collect::<Vec<_>>()
                .join(" "),
            2..=4 => {
                let indent = pick.one(&["", "", " ", "  ", "   ", "    "]);
                generated_fence(pick, indent).join("\n")
            }
            5 => format!("- Item\n\n{}", generated_fence(pick, "  ").join("\n")),
            6 => format!("- {}", generated_fence(pick, "").join("\n")),
            _ => generated_fence(pick, "")
                .iter()
                .map(|line| format!("> {line}"))
                .collect::<Vec<_>>()
                .join("\n"),
        };
        reply.push_str(&part);
    }
    reply
}

/// A fence line's indent, mark, run of marks and the rest: up to three spaces, then three or
/// more backticks or tildes.
fn marks(line: &str) -> Option<(usize, char, usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    let mark = rest.chars().next().filter(|&c| c == '`' || c == '~')?;
    let run = rest.len() - rest.trim_start_matches(mark).len();
    (indent <= 3 && run >= 3).then_some((indent, mark, run, &rest[run..]))
}

/// A drawing's label line in a shown reply: its indent and its ticks.
fn drawing_label(line: &str) -> Option<(&str, &str)> {
    let (indent, mark, run, name) = marks(line)?;
    let named = matches!(name, "mermaid · flowchart" | "mermaid · sequence diagram");
    (mark == '`' && named).then(|| (&line[..indent], &line[indent..indent + run]))
}

/// Checks that `shown` is `text` with whole closed Mermaid fences replaced by drawings that fit
/// `columns`, at most 300 rows each, and every other line unchanged byte for byte. Returns the
/// drawings' kind names.
fn assert_only_fences_drawn(text: &str, shown: &str, columns: usize) -> Vec<String> {
    let source: Vec<&str> = text.split('\n').collect();
    let lines: Vec<&str> = shown.split('\n').collect();
    let closes = |line: &str, (mark, run): (char, usize)| {
        marks(line).is_some_and(|(_, closing, count, rest)| {
            closing == mark && count >= run && rest.chars().all(|c| matches!(c, ' ' | '\t' | '\r'))
        })
    };
    let mut kinds = Vec::new();
    // The fence of any language open in the source's text so far: its mark and run.
    let mut open: Option<(char, usize)> = None;
    let (mut s, mut o) = (0, 0);
    while o < lines.len() {
        let Some((indent, ticks)) =
            drawing_label(lines[o]).filter(|_| source.get(s) != Some(&lines[o]))
        else {
            assert_eq!(
                Some(&lines[o]),
                source.get(s),
                "line {o} of\n{shown}\nfrom\n{text}"
            );
            open = match (open, marks(source[s])) {
                (Some(fence), _) if closes(source[s], fence) => None,
                (None, Some((_, mark, run, info))) if mark == '~' || !info.contains('`') => {
                    Some((mark, run))
                }
                (open, _) => open,
            };
            s += 1;
            o += 1;
            continue;
        };
        // The source opens a Mermaid fence at the same indent here, inside no other fence, and
        // closes it.
        assert_eq!(
            open, None,
            "a fence drawn inside another in\n{shown}\nfrom\n{text}"
        );
        let (at, mark, run, info) = marks(source[s]).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(&source[s][..at], indent, "{text}");
        assert!(mark == '~' || !info.contains('`'), "{text}");
        assert_eq!(text::trim(info).to_lowercase(), "mermaid", "{text}");
        let closer = source[s + 1..]
            .iter()
            .position(|line| closes(line, (mark, run)))
            .unwrap_or_else(|| panic!("an unclosed fence drawn in\n{shown}\nfrom\n{text}"));
        let end = lines[o + 1..]
            .iter()
            .position(|line| *line == format!("{indent}{ticks}"))
            .unwrap_or_else(|| panic!("an unclosed drawing in\n{shown}"));
        assert!(end <= 300, "{end} rows in\n{shown}");
        for row in &lines[o + 1..o + 1 + end] {
            let row = row
                .strip_prefix(indent)
                .unwrap_or_else(|| panic!("{row:?}"));
            assert!(
                text::width(row) + 2 + indent.len() <= columns,
                "{row:?} at {columns} in\n{shown}"
            );
        }
        kinds.push(lines[o][indent.len() + ticks.len()..].to_owned());
        s += closer + 2;
        o += end + 2;
    }
    assert_eq!(s, source.len(), "\n{shown}\nfrom\n{text}");
    kinds
}

/// A fence comes from the Model: no reply may panic or hang the shell. A few hundred generated
/// replies at widths from 1 to 600 each draw within their columns or keep their fences, and the
/// text outside the drawn fences stays as it was, byte for byte.
#[test]
fn generated_replies_keep_their_text_and_draw_within_the_columns() {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::time::{Duration, Instant};

    let mut pick = Pick(0x0096_2026);
    let (mut flowcharts, mut sequences, mut calls) = (0, 0, 0);
    let mut slowest = Duration::ZERO;
    for case in 0..400 {
        let reply = generated_reply(&mut pick);
        let mut widths = vec![1, 2, 600];
        widths.extend((0..4).map(|_| 1 + pick.below(600)));
        for columns in widths {
            let start = Instant::now();
            let shown = catch_unwind(AssertUnwindSafe(|| real(&reply, Some(columns))))
                .unwrap_or_else(|_| panic!("case {case} at {columns} panicked on\n{reply}"));
            slowest = slowest.max(start.elapsed());
            calls += 1;
            for kind in assert_only_fences_drawn(&reply, &shown, columns) {
                match kind.as_str() {
                    "mermaid · flowchart" => flowcharts += 1,
                    _ => sequences += 1,
                }
            }
        }
        // Unknown columns are 80.
        assert_only_fences_drawn(&reply, &real(&reply, None), 80);
    }
    assert!(flowcharts > 0 && sequences > 0, "{flowcharts} {sequences}");
    eprintln!(
        "{calls} calls: {flowcharts} flowcharts and {sequences} sequence diagrams drawn, \
         slowest call {slowest:?}"
    );
}

/// A Model can quote the label as an ordinary info string before a real drawing.
#[test]
fn generated_checker_keeps_a_literal_drawing_label() {
    let literal = "```mermaid · flowchart\nquoted\n```";
    let text = format!("{literal}\n{FENCE}");
    let drawn = real(&text, Some(80));
    assert_eq!(drawn, format!("{literal}\n{DRAWN}"));
    assert_eq!(
        assert_only_fences_drawn(&text, &drawn, 80),
        ["mermaid · flowchart"]
    );
}

/// The same fence scan surrounds both parsers. The initial check needs an ASCII
/// opener somewhere in the reply. Only then does the scan trim whole info strings.
#[test]
fn both_kinds_use_the_same_openers_closers_and_indent_budget() {
    for (body, label) in [
        ("graph LR\nA", "flowchart"),
        ("sequenceDiagram\nparticipant A", "sequence diagram"),
    ] {
        let draw = |source: &str| real(source, Some(80));
        let name = format!("```mermaid · {label}\n");
        let plain = format!("```mermaid\n{body}\n```");
        let expected = draw(&plain);
        assert!(expected.starts_with(&name));
        let unusual = format!("~~~\u{a0}mermaid\n{body}\n~~~");
        assert_eq!(draw(&unusual), unusual);
        assert_eq!(
            draw(&format!("{plain}\n{unusual}")),
            format!("{expected}\n{expected}")
        );
        for mark in ["`", "~"] {
            let three = mark.repeat(3);
            let two = mark.repeat(2);
            let fence = |indent: &str, open: &str, end: &str| {
                format!("{indent}{open}\tMermaid \r\n{body}\n{end}")
            };
            let good = fence("   ", &three, &format!("   {three} \t\r"));
            let indented = expected
                .lines()
                .map(|s| format!("   {s}"))
                .collect::<Vec<_>>()
                .join("\n");
            assert_eq!(draw(&good), indented);
            for refused in [
                fence("    ", &three, &three),
                fence("", &two, &three),
                fence("", &three, &two),
                fence("", &three, &format!("    {three}")),
            ] {
                assert_eq!(draw(&refused), refused);
            }
        }
        // Leaving a single leading space on the last body line takes it one unit over.
        let (header, line) = body.split_once('\n').unwrap();
        let spaces = " ".repeat(20_000 - units(body));
        let source =
            |indent: &str| format!("  ~~~mermaid\n  {header}\n{indent}{line}{spaces}\n~~~");
        assert!(draw(&source("  ")).trim_start().starts_with(&name));
        assert_eq!(draw(&source(" ")), source(" "));
    }
}

/// The growth ceiling is not an input cutoff. Fill 60,000 units with three closed
/// fences, two at the body limit and one using all remaining space. Both kinds
/// produce exactly 300 rows when they fit.
#[test]
fn a_60000_unit_reply_draws_both_kinds_at_the_row_limit() {
    use std::time::{Duration, Instant};

    let fence = |body: String, size: usize| {
        let spaces = " ".repeat(size - units(&body));
        format!("```mermaid\n{body}{spaces}\n```")
    };
    let flow = fence(
        format!("graph LR\nA[{}]", vec!["a"; 298].join("<br>")),
        20_000,
    );
    let sequence = fence(
        format!(
            "sequenceDiagram\nparticipant A as {}",
            vec!["a"; 297].join("<br>")
        ),
        20_000,
    );
    let reply = format!("{flow}\n{sequence}\n{}", padded(19_953));
    assert_eq!(units(&reply), 60_000);
    let mut slowest = Duration::ZERO;
    for columns in [1, 80, 120, 600] {
        let start = Instant::now();
        let drawn = shown(&reply, Some(columns));
        let elapsed = start.elapsed();
        slowest = slowest.max(elapsed);
        if columns == 1 {
            assert_eq!(drawn, reply);
        } else {
            assert_eq!(
                assert_only_fences_drawn(&reply, &drawn, columns),
                [
                    "mermaid · flowchart",
                    "mermaid · sequence diagram",
                    "mermaid · flowchart"
                ]
            );
            assert_eq!(drawn.lines().count(), 302 + 302 + 5);
        }
        eprintln!("60,000 units at {columns} columns: {elapsed:?}");
    }
    eprintln!("slowest shown call at 60,000 units: {slowest:?}");
}
