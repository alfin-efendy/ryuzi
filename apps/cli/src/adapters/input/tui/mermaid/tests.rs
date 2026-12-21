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
