//! Flowcharts read and drawn (tickets 93 to 95; research/mermaid-fences.md, section 4).
//! Expected rows are worked out from the traced rules; where a recording shows the same chart
//! (`flow`, `twice`, `group`, `cycle`, `branch`, `compact` of
//! fixtures/terminal/mermaid-fences-120x40.json) its rows are used. The placement's parts are
//! tested in `layout/tests.rs`.

use super::*;

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}

/// The flowchart of `statements`.
fn read(statements: &[&str]) -> Option<Chart> {
    chart(&owned(statements))
}

/// Whether `statements` read as a flowchart.
fn reads(statements: &[&str]) -> bool {
    read(statements).is_some()
}

/// Each node's identifier, label lines and rounding.
fn nodes(chart: &Chart) -> Vec<(&str, Vec<&str>, bool)> {
    chart
        .nodes
        .iter()
        .map(|node| {
            (
                node.id.as_str(),
                node.label.iter().map(String::as_str).collect(),
                node.rounded,
            )
        })
        .collect()
}

/// Each link's ends by identifier.
fn pairs(chart: &Chart) -> Vec<(&str, &str)> {
    chart
        .links
        .iter()
        .map(|link| {
            (
                chart.nodes[link.from].id.as_str(),
                chart.nodes[link.to].id.as_str(),
            )
        })
        .collect()
}

/// The one link of `graph` `A <arrow> B`: its label, stroke and head.
fn arrow(arrow: &str) -> Option<(String, Stroke, bool)> {
    let chart = read(&["graph", &format!("A {arrow} B")])?;
    assert_eq!(pairs(&chart), [("A", "B")], "{arrow}");
    let link = &chart.links[0];
    Some((link.label.clone(), link.stroke, link.head))
}

/// The rows of `statements` drawn in `cells` columns.
fn drawn(statements: &[&str], cells: usize) -> Option<Vec<String>> {
    diagram(&owned(statements), cells)
}

/// The rows of `statements` drawn with all the room they want.
fn rows(statements: &[&str]) -> Vec<String> {
    drawn(statements, 10_000).unwrap_or_else(|| panic!("{statements:?} declined"))
}

// AC2: headers, directions, identifiers, chains and sets.

#[test]
fn both_headers_take_every_direction_and_default_to_top_down() {
    for (header, direction) in [
        ("graph", Direction::Down),
        ("flowchart", Direction::Down),
        ("graph TD", Direction::Down),
        ("graph TB", Direction::Down),
        ("flowchart BT", Direction::Up),
        ("graph LR", Direction::Right),
        ("flowchart RL", Direction::Left),
        ("graph \t\u{a0} LR", Direction::Right),
    ] {
        let chart = read(&[header, "A"]).unwrap_or_else(|| panic!("{header}"));
        assert_eq!(chart.direction, direction, "{header}");
    }
    for header in [
        "Graph LR",
        "FLOWCHART",
        "graph lr",
        "graph Td",
        "graphLR",
        "graph LR TD",
        "graph LR extra",
        "graph-v2",
        "flowchart-elk",
        "graph\u{85}LR",
        "sequenceDiagram",
        "",
    ] {
        assert!(!reads(&[header, "A"]), "{header:?}");
    }
}

#[test]
fn a_flowchart_needs_a_node() {
    assert!(reads(&["graph", "A"]));
    assert!(!reads(&["graph"]));
    assert!(!reads(&["flowchart LR"]));
    assert!(chart(&[]).is_none());
}

#[test]
fn nodes_are_kept_in_the_order_first_seen() {
    let chart = read(&["graph LR", "B --> A", "C", "A --> C_2 --> B", "é9 & _x"]).unwrap();
    assert_eq!(
        chart
            .nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["B", "A", "C", "C_2", "é9", "_x"]
    );
    assert_eq!(pairs(&chart), [("B", "A"), ("A", "C_2"), ("C_2", "B")]);
    // A bare identifier shows itself.
    assert_eq!(nodes(&chart)[0], ("B", vec!["B"], false));
}

#[test]
fn an_identifier_is_letters_numbers_and_underscores_one_utf16_unit_at_a_time() {
    assert_eq!(
        nodes(&read(&["graph", "ä١Ω_"]).unwrap())[0].0,
        "ä١Ω_",
        "letters and numbers of any script"
    );
    // A letter outside the basic plane is two units, neither a letter alone.
    assert!(!reads(&["graph", "A𝔸"]));
    assert!(!reads(&["graph", "𝔸"]));
    for statement in ["A-B", "A.B", "A B", "A$"] {
        assert!(!reads(&["graph", statement]), "{statement}");
    }
}

#[test]
fn sets_expand_left_major_between_each_adjacent_pair() {
    let chart = read(&["graph", "A & B --> C & D --> E"]).unwrap();
    assert_eq!(
        pairs(&chart),
        [
            ("A", "C"),
            ("A", "D"),
            ("B", "C"),
            ("B", "D"),
            ("C", "E"),
            ("D", "E")
        ]
    );
    let chart = read(&["graph", "A&B", "B &\tC"]).unwrap();
    assert_eq!(nodes(&chart).len(), 3);
    assert!(chart.links.is_empty());
}

#[test]
fn a_set_or_chain_with_a_missing_node_fails() {
    assert!(reads(&["graph", "A --> B & C"]));
    for statement in [
        "A -->",
        "--> B",
        "A --> & B",
        "A & --> B",
        "A &",
        "& A",
        "A --> B &",
        "A --> B -->",
        "A --> --> B",
    ] {
        assert!(!reads(&["graph", statement]), "{statement}");
    }
}

#[test]
fn invalid_or_trailing_syntax_fails_the_flowchart() {
    // A single word is a node, whatever it means elsewhere.
    assert!(reads(&["graph", "style"]));
    assert!(reads(&["graph", "direction"]));
    for statement in [
        "A B",
        "A --> B C",
        "A --> B %% note",
        "style A fill:red",
        "direction LR",
        "classDef c fill:red",
        "class A c",
        "click A call()",
        "linkStyle 0 stroke:red",
        "A --> B]",
        "A[x] y",
    ] {
        assert!(!reads(&["graph", "A --> B", statement]), "{statement}");
    }
    // `end` closes no group when none is open; a group reads since ticket 95.
    assert!(!reads(&["graph", "A", "end"]));
    assert!(reads(&["graph", "subgraph one", "A", "end"]));
    assert!(reads(&["graph", "subgraph"]));
}

#[test]
fn a_node_twice_in_one_set_fails() {
    assert!(reads(&["graph", "A & B --> C"]));
    assert!(!reads(&["graph", "A & A --> C"]));
    assert!(!reads(&["graph", "C --> A & B & A"]));
    assert!(!reads(&["graph", "A[x] & A"]));
}

#[test]
fn a_directed_pair_twice_fails_and_its_reverse_and_a_self_link_do_not() {
    let chart = read(&["graph", "A --> B", "B --> A", "A --> A"]).unwrap();
    assert_eq!(pairs(&chart), [("A", "B"), ("B", "A"), ("A", "A")]);
    assert!(!reads(&["graph", "A --> B", "A --- B"]));
    assert!(!reads(&["graph", "A --> B --> A --> B"]));
    assert!(!reads(&["graph", "A & B --> C", "B -.-> C"]));
}

/// `count` identifiers `<prefix>0`, `<prefix>1` and so on, joined by ` & `.
fn set(prefix: &str, count: usize) -> String {
    (0..count)
        .map(|n| format!("{prefix}{n}"))
        .collect::<Vec<_>>()
        .join(" & ")
}

#[test]
fn two_hundred_nodes_are_read_and_one_more_fails() {
    let many = set("N", 200);
    assert_eq!(read(&["graph", &many]).unwrap().nodes.len(), 200);
    assert!(!reads(&["graph", &many, "M"]));
    // Reuse is no new node.
    assert!(reads(&["graph", &many, "N0 --> N199"]));
}

#[test]
fn four_hundred_pairs_are_read_and_one_more_fails() {
    let fan = format!("{} --> {}", set("A", 20), set("B", 20));
    assert_eq!(read(&["graph", &fan]).unwrap().links.len(), 400);
    assert!(!reads(&["graph", &fan, "C --> D"]));
    // A set that would pass the limit fails before its pairs are kept.
    let wider = format!("{} --> {}", set("A", 20), set("B", 21));
    assert!(!reads(&["graph", &wider]));
}

// AC3: shapes and labels.

#[test]
fn all_eight_shapes_are_read_longest_opener_first() {
    let chart = read(&[
        "graph",
        "A((a)) & B([b]) & C[[c]] & D[(d)] & E{{e}} & F[f] & G(g) & H{h}",
    ])
    .unwrap();
    assert_eq!(
        nodes(&chart),
        [
            ("A", vec!["a"], true),
            ("B", vec!["b"], true),
            ("C", vec!["c"], false),
            ("D", vec!["d"], true),
            ("E", vec!["e"], false),
            ("F", vec!["f"], false),
            ("G", vec!["g"], true),
            ("H", vec!["h"], false),
        ]
    );
}

#[test]
fn a_label_reads_to_its_first_closer_and_is_normalised() {
    let label =
        |statement: &str| read(&["graph", statement]).map(|chart| nodes(&chart)[0].1.join("|"));
    assert_eq!(label("A[ one <br/> two ]").as_deref(), Some("one|two"));
    assert_eq!(label("A[a(b)c]").as_deref(), Some("a(b)c"));
    // The closer of `((` is `))`, not the first `)`.
    assert_eq!(label("A((a)b))").as_deref(), Some("a)b"));
    // What follows the first closer is no part of the label.
    assert_eq!(label("A[a]b]"), None);
    assert_eq!(label("A{{a}b}}").as_deref(), Some("a}b"));
    assert_eq!(label("A[]").as_deref(), Some(""));
    assert_eq!(label("A[ /x]").as_deref(), Some("/x"));
}

#[test]
fn a_quoted_label_may_hold_its_closer() {
    let label =
        |statement: &str| read(&["graph", statement]).map(|chart| nodes(&chart)[0].1.join("|"));
    assert_eq!(label("A[\"a]b\"]").as_deref(), Some("a]b"));
    assert_eq!(label("A(\"a)b\")").as_deref(), Some("a)b"));
    assert_eq!(label("A[\"x\" \t]").as_deref(), Some("x"));
    assert_eq!(label("A[\"/x\"]").as_deref(), Some("/x"));
    // Only white space may stand between the closing quote and the closer.
    assert_eq!(label("A[\"x\" y]"), None);
    // A quote that never closes.
    assert_eq!(label("A[\"x]"), None);
    // A quote that closes with no closer after it.
    assert_eq!(label("A[\"x\""), None);
}

#[test]
fn a_shape_without_its_closer_fails() {
    assert!(reads(&["graph", "A[x]"]));
    for statement in [
        "A[x", "A((x)", "A([x)", "A[(x]", "A{{x}", "A{x", "A(x", "A[[x]",
    ] {
        assert!(!reads(&["graph", statement]), "{statement}");
    }
}

#[test]
fn a_label_may_not_start_with_a_slash_or_backslash() {
    assert!(reads(&["graph", "A[x/]"]));
    for statement in ["A[/x/]", "A[\\x\\]", "A(/x)", "A[/]"] {
        assert!(!reads(&["graph", statement]), "{statement}");
    }
}

#[test]
fn a_class_after_a_node_fails() {
    assert!(reads(&["graph", "A[x] --> B"]));
    for statement in ["A:::c", "A[x]:::c", "A --> B:::c", "A::: --> B"] {
        assert!(!reads(&["graph", statement]), "{statement}");
    }
    // Two colons are no class.
    assert!(!reads(&["graph", "A::c"]));
}

#[test]
fn bare_reuse_keeps_the_label_and_its_rounding() {
    let chart = read(&["graph", "A(Start)", "A --> B", "A"]).unwrap();
    assert_eq!(nodes(&chart)[0], ("A", vec!["Start"], true));
}

#[test]
fn a_repeated_label_resets_the_rounding() {
    let chart = read(&["graph", "A(x)", "A[x]"]).unwrap();
    assert_eq!(nodes(&chart)[0], ("A", vec!["x"], false));
    let chart = read(&["graph", "A[x<br>y]", "A((\"x<BR />y\"))"]).unwrap();
    assert_eq!(nodes(&chart)[0], ("A", vec!["x", "y"], true));
}

#[test]
fn a_label_may_replace_the_identifier_once() {
    let chart = read(&["graph", "A --> B", "A[First]"]).unwrap();
    assert_eq!(nodes(&chart)[0], ("A", vec!["First"], false));
    // A label equal to the identifier may still be replaced.
    let chart = read(&["graph", "A[A]", "A(Next)"]).unwrap();
    assert_eq!(nodes(&chart)[0], ("A", vec!["Next"], true));
    // A custom label conflicts with any other.
    assert!(!reads(&["graph", "A[First]", "A[Second]"]));
    assert!(!reads(&["graph", "A[First] --> A(Second)"]));
    assert!(!reads(&["graph", "A[x<br>y]", "A[x y]"]));
}

/// A distinct 16-cell identifier.
fn long_id(n: usize) -> String {
    format!("identifier{n:06}")
}

#[test]
fn hidden_identifiers_cost_at_most_128_cells() {
    let hidden: Vec<String> = (0..8).map(|n| format!("{}[x]", long_id(n))).collect();
    let mut statements: Vec<&str> = vec!["graph"];
    statements.extend(hidden.iter().map(String::as_str));
    assert!(reads(&statements), "8 x 16 = 128 cells");
    // A shown identifier costs nothing.
    statements.push("B");
    statements.push("C[C]");
    assert!(reads(&statements));
    statements.push("D[x]");
    assert!(!reads(&statements), "129 cells");
    // An identifier wider than 16 cells cannot be hidden at all.
    assert!(reads(&["graph", "identifier1234567"]));
    assert!(reads(&["graph", "identifier123456[x]"]));
    assert!(!reads(&["graph", "identifier1234567[x]"]));
    assert!(!reads(&[
        "graph",
        "identifier1234567[identifier1234567<br>x]"
    ]));
}

// AC4: links.

#[test]
fn every_link_form_reads_its_stroke_head_and_label() {
    let solid = Stroke::Solid;
    let thick = Stroke::Thick;
    let dotted = Stroke::Dotted;
    for (text, label, stroke, head) in [
        ("-->", "", solid, true),
        ("---", "", solid, false),
        ("==>", "", thick, true),
        ("===", "", thick, false),
        ("-.->", "", dotted, true),
        ("-.-", "", dotted, false),
        ("-- go -->", "go", solid, true),
        ("== ok ===", "ok", thick, false),
        ("-. wait .->", "wait", dotted, true),
        ("-. wait .-", "wait", dotted, false),
        ("---->", "", solid, true),
        ("-------", "", solid, false),
        ("====>", "", thick, true),
        ("-...->", "", dotted, true),
        ("-.--", "", dotted, false),
        ("-- go ----->", "go", solid, true),
        ("== a<br>b ==>", "a b", thick, true),
        // The label runs to the first `.-`, the dots before it included.
        ("-. x ...->", "x ..", dotted, true),
        ("-->|yes|", "yes", solid, true),
        ("---| a b |", "a b", solid, false),
        ("-.->|x|", "x", dotted, true),
        ("==> \t|x|", "x", thick, true),
        ("-->|a<br>b|", "a b", solid, true),
        ("-->||", "", solid, true),
        ("-- --> ", "", solid, true),
    ] {
        assert_eq!(
            arrow(text),
            Some((label.to_owned(), stroke, head)),
            "{text:?}"
        );
    }
    // Without spaces.
    let chart = read(&["graph", "A-->B==>C-.-D"]).unwrap();
    assert_eq!(pairs(&chart), [("A", "B"), ("B", "C"), ("C", "D")]);
}

#[test]
fn runs_too_short_fail() {
    assert!(arrow("---").is_some() && arrow("-->").is_some());
    for text in [
        "->", "-", "=>", "=", "--", "==", "-- go --", "== ok ==", "-.", "-. x", "-. x .", "--- x",
        "-- x ->",
    ] {
        assert_eq!(arrow(text), None, "{text:?}");
    }
}

#[test]
fn a_cross_a_circle_or_a_reversed_end_fails() {
    for text in [
        "--x",
        "--o",
        "---x",
        "---o",
        "--<",
        "==x",
        "-.-x",
        "-.-o",
        "-.->x",
        "-- go --x",
        "<-->",
    ] {
        assert_eq!(arrow(text), None, "{text:?}");
    }
    // An unspaced bare target after a run without a head.
    assert!(!reads(&["graph", "A---oops"]));
    assert!(reads(&["graph", "A--- oops"]));
    assert!(reads(&["graph", "A-->oops"]));
}

#[test]
fn a_pipe_label_needs_its_second_pipe_and_no_inline_label() {
    assert_eq!(arrow("-->|a"), None);
    assert_eq!(arrow("-- go -->|yes|"), None);
    // A blank inline label leaves room for the pipes.
    assert_eq!(
        arrow("--   -->|yes|"),
        Some(("yes".to_owned(), Stroke::Solid, true))
    );
}

#[test]
fn an_inline_label_reads_to_the_next_double_run() {
    // The label ends at the first `--`, wherever it stands.
    assert_eq!(
        arrow("-- a-b -->"),
        Some(("a-b".to_owned(), Stroke::Solid, true))
    );
    assert_eq!(arrow("-- a--b -->"), None);
    assert_eq!(
        arrow("-. a.b .->"),
        Some(("a.b".to_owned(), Stroke::Dotted, true))
    );
}

// AC5: simple paths placed and painted.

#[test]
fn a_path_runs_in_each_direction_and_its_reflection() {
    // fixtures `flow` (LR) and `twice` (RL).
    assert_eq!(
        rows(&["flowchart LR", "A --> B"]),
        ["┌───┐   ┌───┐", "│ A ├──▶│ B │", "└───┘   └───┘"]
    );
    assert_eq!(
        rows(&["flowchart RL", "B --> C"]),
        ["┌───┐   ┌───┐", "│ C │◀──┤ B │", "└───┘   └───┘"]
    );
    let down = [
        "┌───┐",
        "│ A │",
        "└─┬─┘",
        "  │",
        "  ▼",
        "┌───┐",
        "│ B │",
        "└───┘",
    ];
    assert_eq!(rows(&["graph TD", "A --> B"]), down);
    assert_eq!(rows(&["graph", "A --> B"]), down);
    assert_eq!(rows(&["graph TB", "A --> B"]), down);
    assert_eq!(
        rows(&["graph BT", "A --> B"]),
        [
            "┌───┐",
            "│ B │",
            "└───┘",
            "  ▲",
            "  │",
            "┌─┴─┐",
            "│ A │",
            "└───┘"
        ]
    );
}

#[test]
fn a_chain_takes_a_rank_per_node() {
    assert_eq!(
        rows(&["graph LR", "A --> B --> C"]),
        [
            "┌───┐   ┌───┐   ┌───┐",
            "│ A ├──▶│ B ├──▶│ C │",
            "└───┘   └───┘   └───┘"
        ]
    );
    // Nodes are ranked by their links, not by when they were seen.
    assert_eq!(
        rows(&["graph TD", "C", "B --> C", "A --> B"]),
        [
            "┌───┐",
            "│ A │",
            "└─┬─┘",
            "  │",
            "  ▼",
            "┌───┐",
            "│ B │",
            "└─┬─┘",
            "  │",
            "  ▼",
            "┌───┐",
            "│ C │",
            "└───┘"
        ]
    );
    // One node is a path too (fixture `twice`).
    assert_eq!(rows(&["graph LR", "A"]), ["┌───┐", "│ A │", "└───┘"]);
}

#[test]
fn boxes_of_one_path_share_their_centre() {
    assert_eq!(
        rows(&["graph LR", "A[one<br>two] --> B"]),
        [
            "┌─────┐",
            "│ one │   ┌───┐",
            "│ two ├──▶│ B │",
            "└─────┘   └───┘"
        ]
    );
    assert_eq!(
        rows(&["graph TD", "A --> B[wide label]"]),
        [
            "     ┌───┐",
            "     │ A │",
            "     └─┬─┘",
            "       │",
            "       ▼",
            "┌────────────┐",
            "│ wide label │",
            "└────────────┘"
        ]
    );
    // An even width centres a narrower line on the floor.
    assert_eq!(
        rows(&["graph TD", "A[ab] --- B"]),
        [
            "┌────┐",
            "│ ab │",
            "└──┬─┘",
            "   │",
            "   │",
            " ┌─┴─┐",
            " │ B │",
            " └───┘"
        ]
    );
}

#[test]
fn rounded_shapes_round_their_corners() {
    assert_eq!(
        rows(&["graph LR", "A(Start) --> B((End))"]),
        [
            "╭───────╮   ╭─────╮",
            "│ Start ├──▶│ End │",
            "╰───────╯   ╰─────╯"
        ]
    );
}

#[test]
fn each_stroke_paints_the_straight_cells_of_its_link() {
    for (link, middle) in [
        ("-->", "│ A ├──▶│ B │"),
        ("---", "│ A ├───┤ B │"),
        ("==>", "│ A ├━━▶│ B │"),
        ("===", "│ A ├━━━┤ B │"),
        ("-.->", "│ A ├┄┄▶│ B │"),
        ("-.-", "│ A ├┄┄┄┤ B │"),
        ("---->", "│ A ├──▶│ B │"),
    ] {
        assert_eq!(
            rows(&["graph LR", &format!("A {link} B")])[1],
            middle,
            "{link}"
        );
    }
    assert_eq!(
        rows(&["graph TD", "A ==> B"])[2..5],
        ["└─┬─┘", "  ┃", "  ▼"]
    );
    assert_eq!(
        rows(&["graph TD", "A -.- B"])[2..6],
        ["└─┬─┘", "  ┆", "  ┆", "┌─┴─┐"]
    );
}

#[test]
fn an_arrowhead_leaves_the_box_it_points_at_unjoined() {
    // The head takes the cell before the box, whose edge stays plain; without a head the link
    // joins the edge.
    assert_eq!(rows(&["graph BT", "A --> B"])[2], "└───┘");
    assert_eq!(rows(&["graph BT", "A --- B"])[2], "└─┬─┘");
    assert_eq!(rows(&["graph RL", "A --> B"])[1], "│ B │◀──┤ A │");
    assert_eq!(rows(&["graph RL", "A --- B"])[1], "│ B ├───┤ A │");
}

#[test]
fn a_label_sits_on_its_link() {
    // fixture `group` without its summary row.
    assert_eq!(
        rows(&["flowchart TB", "A[Top] -->|go| B(Done)"]),
        [
            " ┌─────┐",
            " │ Top │",
            " └──┬──┘",
            "    │",
            "   go",
            "    ▼",
            "╭──────╮",
            "│ Done │",
            "╰──────╯"
        ]
    );
    let across = [
        "┌───┐        ┌───┐",
        "│ A ├─ yes ─▶│ B │",
        "└───┘        └───┘",
    ];
    assert_eq!(rows(&["graph LR", "A -->|yes| B"]), across);
    assert_eq!(rows(&["graph LR", "A -- yes --> B"]), across);
    assert_eq!(rows(&["graph RL", "A -.-|yes| B"])[1], "│ B ├┄┄ yes ┄┤ A │");
    // A label wider than its boxes widens the slot it lands in.
    assert_eq!(
        rows(&["graph TD", "A -->|a long label| B"]),
        [
            "     ┌───┐",
            "     │ A │",
            "     └─┬─┘",
            "       │",
            " a long label",
            "       ▼",
            "     ┌───┐",
            "     │ B │",
            "     └───┘"
        ]
    );
}

#[test]
fn a_drawing_fits_its_exact_width_and_one_cell_less_declines() {
    let across = ["graph LR", "A --> B"];
    assert!(drawn(&across, 13).is_some());
    assert_eq!(drawn(&across, 12), None);
    let down = ["graph TD", "A[abc] --> B"];
    assert!(drawn(&down, 7).is_some());
    assert_eq!(drawn(&down, 6), None);
    // fixture `edge` and `over` at 80 columns: 78 cells offered.
    let z = |count: usize| format!("A[{}] --> B", "Z".repeat(count));
    assert!(drawn(&["graph LR", &z(66)], 78).is_some());
    assert_eq!(drawn(&["graph LR", &z(67)], 78), None);
}

#[test]
fn a_drawing_holds_at_most_400000_cells() {
    // A first label of `count` Zs and 97 more lines: 100 rows by `count` + 12 columns.
    let tall = |count: usize| format!("A[{}{}] --> B", "Z".repeat(count), "<br>x".repeat(97));
    let fits = drawn(&["graph LR", &tall(3988)], 100_000).unwrap();
    assert_eq!(fits.len(), 100);
    assert_eq!(text::width(&fits[0]), 3992);
    assert_eq!(drawn(&["graph LR", &tall(3989)], 100_000), None);

    // One box, seven rows by 57,143 columns, is exactly 400,001 cells even
    // at compact spacing. Exercise the parser directly, outside the fence limit.
    let wide = |n| format!("A[{}<br>x<br>x<br>x<br>x]", "Z".repeat(n));
    assert!(drawn(&["graph LR", &wide(57_138)], 57_143).is_some());
    assert_eq!(drawn(&["graph LR", &wide(57_139)], 57_143), None);
}

#[test]
fn return_links_and_groups_draw() {
    for statements in [
        &["graph LR", "A --> A"][..],
        &["graph LR", "A --> B --> A"],
        &["graph LR", "A --> B --> C --> A"],
        &["graph LR", "subgraph one", "A --> B", "end"],
    ] {
        assert!(drawn(statements, 120).is_some(), "{statements:?}");
    }
}

// Ticket 94: forward graphs.

/// The fence of `branch` (fixture, `seed-*`).
const BRANCH: [&str; 5] = [
    "graph LR",
    "A(Start) -->|yes| B{Read}",
    "A -.-> C[Wait]",
    "B ==> D((End))",
    "C --> D",
];

#[test]
fn the_recorded_branch_draws_its_split_and_join() {
    // Rounded ends, the yes label on the first track, a dotted and a thick stroke, and the join
    // sharing one track into End.
    let recorded = [
        "                   ┌──────┐",
        "          ┌─ yes ─▶│ Read ├━┐",
        "╭───────╮ │        └──────┘ ┃   ╭─────╮",
        "│ Start ├┄┤                 ├━━▶│ End │",
        "╰───────╯ ┆        ┌──────┐ │   ╰─────╯",
        "          └┄┄┄┄┄┄┄▶│ Wait ├─┘",
        "                   └──────┘",
    ];
    // At 120 and at 80 columns: 118 and 78 cells offered.
    assert_eq!(drawn(&BRANCH, 118).unwrap(), recorded);
    assert_eq!(drawn(&BRANCH, 78).unwrap(), recorded);
    // 39 columns wide: exactly fits, one less does not, at either spacing.
    assert!(drawn(&BRANCH, 39).is_some());
    assert_eq!(drawn(&BRANCH, 38), None);
}

/// The fence of `compact` (fixture, `more-*`): two boxes of `count` Xs and Ys side by side.
fn compact(count: usize) -> Vec<String> {
    owned(&[
        "graph TD",
        &format!("A[{}] & B[{}]", "X".repeat(count), "Y".repeat(count)),
    ])
}

/// Two boxes of `count` Xs and Ys, `between` cells apart.
fn side_by_side(count: usize, between: usize) -> Vec<String> {
    let gap = " ".repeat(between);
    let edge = "─".repeat(count + 2);
    vec![
        format!("┌{edge}┐{gap}┌{edge}┐"),
        format!("│ {} │{gap}│ {} │", "X".repeat(count), "Y".repeat(count)),
        format!("└{edge}┘{gap}└{edge}┘"),
    ]
}

#[test]
fn the_recorded_compact_takes_the_tighter_spacing_when_the_normal_one_is_too_wide() {
    // more-*-80: 78 cells for 79 at normal spacing, 77 compact.
    assert_eq!(
        diagram(&compact(34), 78).unwrap(),
        [
            "┌────────────────────────────────────┐ ┌────────────────────────────────────┐",
            "│ XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX │ │ YYYYYYYYYYYYYYYYYYYYYYYYYYYYYYYYYY │",
            "└────────────────────────────────────┘ └────────────────────────────────────┘",
        ]
    );
    // more-*-120: 118 cells for 119 at normal spacing, 117 compact.
    assert_eq!(diagram(&compact(54), 118).unwrap(), side_by_side(54, 1));
    // Room for normal spacing: three cells apart.
    assert_eq!(diagram(&compact(34), 79).unwrap(), side_by_side(34, 3));
    assert_eq!(diagram(&compact(54), 119).unwrap(), side_by_side(54, 3));
    // Too wide even compact.
    assert_eq!(diagram(&compact(34), 76), None);
    assert_eq!(diagram(&compact(54), 116), None);
    // Side by side across horizontal ranks: one cell apart.
    assert_eq!(
        rows(&["graph LR", "A & B"]),
        ["┌───┐", "│ A │", "└───┘", "", "┌───┐", "│ B │", "└───┘"]
    );
}

#[test]
fn branches_joins_and_side_by_side_nodes_draw() {
    for statements in [
        &["graph LR", "A --> B & C"][..],
        &["graph LR", "A & B --> C"],
        &["graph LR", "A & B"],
        &["graph LR", "A", "B"],
        &["graph TD", "A --> B --> C", "A --> C"],
        &["graph BT", "A --> B & C --> D"],
        &["graph RL", "A -->|x| B --> C", "A --> D --> C"],
    ] {
        assert!(drawn(statements, 120).is_some(), "{statements:?}");
    }
}

#[test]
fn a_link_across_ranks_runs_through_a_crossing_on_each_rank_between() {
    // A --> C waits for C's rank after B: it passes rank 1 under B and joins B --> C on its track.
    assert_eq!(
        rows(&["graph LR", "A --> B --> C", "A --> C"]),
        [
            "          ┌───┐",
            "      ┌──▶│ B ├─┐",
            "┌───┐ │   └───┘ │   ┌───┐",
            "│ A ├─┤         ├──▶│ C │",
            "└───┘ └─────────┘   └───┘",
        ]
    );
}

#[test]
fn a_labelled_link_into_a_join_keeps_its_source() {
    assert!(drawn(&["graph LR", "A --> C", "B --> C"], 120).is_some());
    assert!(drawn(&["graph LR", "A -->|x| C"], 120).is_some());
    assert_eq!(drawn(&["graph LR", "A -->|x| C", "B --> C"], 120), None);
    assert_eq!(drawn(&["graph LR", "A --> C", "B -- x --> C"], 120), None);
}

#[test]
fn a_link_twice_keeps_its_source() {
    assert!(drawn(&["graph LR", "A --> B", "B --> A2"], 120).is_some());
    assert_eq!(drawn(&["graph LR", "A --> B", "A --> B"], 120), None);
    assert_eq!(drawn(&["graph LR", "A --> B", "A -.- B"], 120), None);
}

/// A chain `N0` to `N100` (100 spans) and links from `N0` to each of `far`.
fn spans(far: &[usize]) -> Vec<String> {
    let mut statements = owned(&["graph LR"]);
    let chain: Vec<String> = (0..=100).map(|n| format!("N{n}")).collect();
    statements.push(chain.join(" --> "));
    statements.extend(far.iter().map(|n| format!("N0 --> N{n}")));
    statements
}

#[test]
fn links_may_span_1000_ranks_together_and_not_1001() {
    // 100 + (100 + 99 + ... + 92) + 36 = 1,000.
    let far: Vec<usize> = (92..=100).rev().chain([36]).collect();
    assert!(diagram(&spans(&far), 100_000).is_some());
    let far: Vec<usize> = (92..=100).rev().chain([37]).collect();
    assert_eq!(diagram(&spans(&far), 100_000), None);
}

#[test]
fn generated_charts_decline_or_fit_the_offered_columns() {
    use std::time::{Duration, Instant};

    let mut seed = 0x0094_2026_u32;
    let mut pick = |limit: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % limit
    };
    let directions = ["TD", "BT", "LR", "RL", "TB"];
    let labels = [
        "x",
        "中",
        "a中b",
        "e\u{301}",
        "🌙",
        "top<br>bottom",
        "long label",
    ];
    let arrows = ["-->", "==>", "-.->", "---", "-->|中|", "== yes ==>"];
    let mut drawn = 0;
    let mut slowest = Duration::ZERO;
    for case in 0..3_020 {
        let direction = directions[case % directions.len()];
        let mut statements = vec![format!("graph {direction}")];
        let limits = case >= 3_000;
        let columns = if limits { 600 } else { case % 600 + 1 };
        if limits {
            // Four chains of 50 nodes. Each has 100 pairs spanning
            // 49 + 46 × 4 + 4 × 3 + 5 = 250 ranks, hence 1,000 in all.
            for chain in 0..4 {
                let first = chain * 50;
                for (step, starts) in [(1, 49), (4, 46), (3, 4), (5, 1)] {
                    for start in 0..starts {
                        let from = first + start;
                        let arrow = arrows[pick(4)];
                        statements.push(format!("{from} {arrow} {}", from + step));
                    }
                }
            }
            let chart = chart(&statements).unwrap();
            assert_eq!((chart.nodes.len(), chart.links.len()), (200, 400));
        } else {
            let count = if case % 20 == 0 { 200 } else { 2 + pick(20) };
            for node in 0..count {
                if node < 20 {
                    let label = labels[pick(labels.len())];
                    statements.push(format!("{node}[{label}]"));
                } else {
                    statements.push(node.to_string());
                }
            }
            // Forward links in varying insertion order, with some deliberate refusals.
            for _ in 0..pick(count * 2 - 1) {
                let from = pick(count - 1);
                let to = from + 1 + pick(count - from - 1);
                let arrow = arrows[pick(arrows.len())];
                statements.push(format!("{from} {arrow} {to}"));
            }
            match case % 13 {
                0 => statements.push("0 --> 0".into()),
                1 => statements.extend(owned(&["0 --> 1", "0 --> 1"])),
                2 => statements.push("1 --> 0 --> 1".into()),
                _ => {}
            }
        }
        let start = Instant::now();
        let result = diagram(&statements, columns);
        if limits {
            slowest = slowest.max(start.elapsed());
        }
        if let Some(rows) = result {
            drawn += 1;
            for row in rows {
                assert!(
                    text::width(&row) <= columns,
                    "case {case} at {columns}: {row}"
                );
            }
        }
    }
    assert!(drawn > 0);
    eprintln!("{drawn} drawings, slowest of 20 calls at the limits: {slowest:?}");
}

#[test]
fn a_flowchart_that_does_not_read_draws_nothing() {
    assert!(drawn(&["graph LR", "A --> B"], 120).is_some());
    assert_eq!(drawn(&["graph LR", "A -->"], 120), None);
    assert_eq!(drawn(&["graph LR", "A[x] y"], 120), None);
}

// Ticket 95: return paths and groups.

/// The drawing of `cycle` (fixture, `more-*`, at both sizes and in both renderers): `graph BT`,
/// `A --> B --> A`. The link back from B leaves B's top, runs down the channel on the right and
/// enters A from below with its head.
const CYCLE: [&str; 12] = [
    "  ┌───┐",
    "  │   │",
    "┌─┴─┐ │",
    "│ B │ │",
    "└───┘ │",
    "  ▲   │",
    "  │   │",
    "┌─┴─┐ │",
    "│ A │ │",
    "└───┘ │",
    "  ▲   │",
    "  └───┘",
];

#[test]
fn the_recorded_cycle_draws_its_return_on_the_right() {
    let statements = ["graph BT", "A --> B --> A"];
    // At 120 and at 80 columns: 118 and 78 cells offered.
    assert_eq!(drawn(&statements, 118).unwrap(), CYCLE);
    assert_eq!(drawn(&statements, 78).unwrap(), CYCLE);
    // Seven columns, the channel's among them: exactly fits, and one fewer does not.
    assert!(drawn(&statements, 7).is_some());
    assert_eq!(drawn(&statements, 6), None);
}

/// The drawing of `group` (fixture, `more-*`, at both sizes and in both renderers): its boxes, then
/// the summary of `subgraph key[One]` with its members' labels.
const GROUP: [&str; 10] = [
    " ┌─────┐",
    " │ Top │",
    " └──┬──┘",
    "    │",
    "   go",
    "    ▼",
    "╭──────╮",
    "│ Done │",
    "╰──────╯",
    "subgraph One: Top, Done",
];

#[test]
fn the_recorded_group_draws_its_summary_below_the_boxes() {
    let statements = [
        "flowchart TB",
        "subgraph key[One]",
        "A[Top] -->|go| B(Done)",
        "end",
    ];
    assert_eq!(drawn(&statements, 118).unwrap(), GROUP);
    assert_eq!(drawn(&statements, 78).unwrap(), GROUP);
    // No rectangle around the group: the chart without it draws the same rows less the summary.
    assert_eq!(
        rows(&["flowchart TB", "A[Top] -->|go| B(Done)"]),
        GROUP[..9]
    );
    // The summary takes 23 cells: it fits exactly, and one cell fewer keeps the source.
    assert!(drawn(&statements, 23).is_some());
    assert_eq!(drawn(&statements, 22), None);
}

#[test]
fn a_self_link_returns_through_its_own_channel() {
    // Out of the box's far side, through a channel beyond the ranks, into its near side.
    assert_eq!(
        rows(&["graph TD", "A --> A"]),
        [
            "  ┌───┐",
            "  ▼   │",
            "┌───┐ │",
            "│ A │ │",
            "└─┬─┘ │",
            "  │   │",
            "  └───┘",
        ]
    );
    assert_eq!(
        rows(&["graph LR", "A --> A"]),
        [
            "    ┌───┐",
            "┌──▶│ A ├─┐",
            "│   └───┘ │",
            "│         │",
            "└─────────┘",
        ]
    );
    // Reflected: the channel's turns swap ends and the text stays upright. The first column is
    // the cell the trailing gap's track leaves free.
    assert_eq!(
        rows(&["graph RL", "A --> A"]),
        [
            "   ┌───┐",
            " ┌─┤ A │◀──┐",
            " │ └───┘   │",
            " │         │",
            " └─────────┘",
        ]
    );
    // The trailing gap's track and the cell after it count toward the width: 12 columns.
    assert!(drawn(&["graph LR", "A --> A"], 12).is_some());
    assert_eq!(drawn(&["graph LR", "A --> A"], 11), None);
    // A vertical channel widens the drawing: seven columns, not five.
    assert!(drawn(&["graph TD", "A --> A"], 7).is_some());
    assert_eq!(drawn(&["graph TD", "A --> A"], 6), None);
}

#[test]
fn a_reverse_pair_returns_from_the_later_rank() {
    assert_eq!(
        rows(&["graph LR", "A --> B", "B --> A"]),
        [
            "    ┌───┐   ┌───┐",
            "┌──▶│ A ├──▶│ B ├─┐",
            "│   └───┘   └───┘ │",
            "│                 │",
            "└─────────────────┘",
        ]
    );
    // Without a head the entry joins its target, in the link's stroke along the channel.
    assert_eq!(
        rows(&["graph LR", "A --> B -.- A"]),
        [
            "    ┌───┐   ┌───┐",
            "┌┄┄┄┤ A ├──▶│ B ├┄┐",
            "┆   └───┘   └───┘ ┆",
            "┆                 ┆",
            "└┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┘",
        ]
    );
}

#[test]
fn a_return_enters_with_its_label_and_head() {
    // Horizontal: the label in the band of the gap before the target, a space either side.
    assert_eq!(
        rows(&["graph LR", "A --> B", "B -->|back| A"]),
        [
            "          ┌───┐   ┌───┐",
            "┌─ back ─▶│ A ├──▶│ B ├─┐",
            "│         └───┘   └───┘ │",
            "│                       │",
            "└───────────────────────┘",
        ]
    );
    // Vertical: the label on the row of the band, over the link, and the slot widened for it.
    assert_eq!(
        rows(&["graph TD", "A --> B", "B -->|back| A"]),
        [
            "   ┌───┐",
            " back  │",
            "   ▼   │",
            " ┌───┐ │",
            " │ A │ │",
            " └─┬─┘ │",
            "   │   │",
            "   ▼   │",
            " ┌───┐ │",
            " │ B │ │",
            " └─┬─┘ │",
            "   │   │",
            "   └───┘",
        ]
    );
}

#[test]
fn a_labelled_return_counts_among_its_targets_links_in() {
    assert!(drawn(&["graph LR", "A --> B", "B -->|back| A"], 120).is_some());
    assert!(drawn(&["graph LR", "A -->|x| A"], 120).is_some());
    assert_eq!(drawn(&["graph LR", "A -->|x| A", "B --> A"], 120), None);
    assert_eq!(
        drawn(&["graph LR", "A --> B", "B -->|back| A", "C --> A"], 120),
        None
    );
    assert_eq!(
        drawn(&["graph LR", "A --> B --> A", "C -->|x| A"], 120),
        None
    );
}

#[test]
fn a_return_link_spans_two_ranks_toward_the_1000() {
    // 100 + (100 + 99 + ... + 92) = 964 spans, and 18 self links of two each: 1,000.
    let far: Vec<usize> = (92..=100).rev().collect();
    let with = |loops: usize, extra: Option<&str>| {
        let mut statements = spans(&far);
        statements.extend((1..=loops).map(|n| format!("N{n} --> N{n}")));
        statements.extend(extra.map(str::to_owned));
        statements
    };
    assert!(diagram(&with(18, None), 100_000).is_some());
    // 17 self links and a link of two ranks: 1,000; of three ranks: 1,001.
    assert!(diagram(&with(17, Some("N0 --> N2")), 100_000).is_some());
    assert_eq!(diagram(&with(17, Some("N0 --> N3")), 100_000), None);
    // A return to an active ancestor ten ranks away also costs exactly two.
    for (distance, fits) in [(2, true), (3, false)] {
        let mut statements = with(16, Some("N10 --> N0"));
        statements.push(format!("N0 --> N{distance}"));
        assert_eq!(diagram(&statements, 100_000).is_some(), fits);
    }
}

#[test]
fn return_channels_count_toward_the_width_and_retry_compact() {
    let statements = ["graph TD", "A[aa] & B[aa]", "A --> A"];
    // Normal spacing: three cells between the boxes, the channel two beyond: 17 columns.
    assert_eq!(
        drawn(&statements, 17).unwrap(),
        [
            "   ┌────────────┐",
            "   ▼            │",
            "┌────┐   ┌────┐ │",
            "│ aa │   │ aa │ │",
            "└──┬─┘   └────┘ │",
            "   │            │",
            "   └────────────┘",
        ]
    );
    // Compact: one cell between the boxes, 15 columns.
    let compact = [
        "   ┌──────────┐",
        "   ▼          │",
        "┌────┐ ┌────┐ │",
        "│ aa │ │ aa │ │",
        "└──┬─┘ └────┘ │",
        "   │          │",
        "   └──────────┘",
    ];
    assert_eq!(drawn(&statements, 16).unwrap(), compact);
    assert_eq!(drawn(&statements, 15).unwrap(), compact);
    assert_eq!(drawn(&statements, 14), None);
}

/// Each group's title and its members' identifiers.
fn groups(chart: &Chart) -> Vec<(&str, Vec<&str>)> {
    chart
        .groups
        .iter()
        .map(|group| {
            let members = group
                .members
                .iter()
                .map(|&node| chart.nodes[node].id.as_str())
                .collect();
            (group.title.as_str(), members)
        })
        .collect()
}

#[test]
fn a_group_is_titled_plainly_or_by_its_name() {
    let chart = read(&[
        "graph TD",
        "subgraph One",
        "A",
        "end",
        "subgraph key[Two<br>lines]",
        "B",
        "end",
        "subgraph  name [ \"Three\" ]",
        "C",
        "end",
    ])
    .unwrap();
    assert_eq!(
        groups(&chart),
        [
            ("One", vec!["A"]),
            ("Two lines", vec!["B"]),
            ("Three", vec!["C"])
        ]
    );
    // A bracket at the start, or a title not ending in one, is part of a plain title.
    let chart = read(&[
        "graph",
        "subgraph [One]",
        "end",
        "subgraph a[b] c",
        "end",
        "A",
    ])
    .unwrap();
    assert_eq!(groups(&chart), [("[One]", vec![]), ("a[b] c", vec![])]);
    // `subgraph` alone is a node.
    assert_eq!(
        nodes(&read(&["graph", "subgraph"]).unwrap())[0].0,
        "subgraph"
    );
}

#[test]
fn a_node_joins_the_group_it_is_first_used_in() {
    // B existed before the group and enters it; a member used again, in or out of its group,
    // stays once and in place.
    let chart = read(&[
        "graph TD",
        "A --> B",
        "subgraph g",
        "C --> B",
        "B --> C",
        "end",
        "C --> D",
    ])
    .unwrap();
    assert_eq!(groups(&chart), [("g", vec!["C", "B"])]);
}

#[test]
fn empty_and_repeated_groups_read() {
    let chart = read(&[
        "graph TD",
        "A",
        "subgraph g",
        "end",
        "subgraph g",
        "A",
        "end",
        "subgraph g",
        "end",
    ])
    .unwrap();
    assert_eq!(
        groups(&chart),
        [("g", vec![]), ("g", vec!["A"]), ("g", vec![])]
    );
    // A group still needs a node in the chart.
    assert!(!reads(&["graph TD", "subgraph g", "end"]));
}

#[test]
fn nested_unmatched_and_unclosed_groups_fail() {
    assert!(reads(&["graph TD", "subgraph a", "A", "end"]));
    assert!(!reads(&[
        "graph TD",
        "subgraph a",
        "subgraph b",
        "A",
        "end",
        "end"
    ]));
    assert!(!reads(&["graph TD", "A", "end"]));
    assert!(!reads(&["graph TD", "subgraph a", "A", "end", "end"]));
    assert!(!reads(&["graph TD", "subgraph a", "A"]));
    assert!(!reads(&[
        "graph TD",
        "subgraph a",
        "A",
        "end",
        "subgraph b"
    ]));
}

#[test]
fn a_group_name_is_letters_numbers_and_underscores_by_scalar() {
    assert!(reads(&["graph TD", "subgraph key_1[One]", "A", "end"]));
    for name in ["a-b", "a b", "a.b", "a$"] {
        let statement = format!("subgraph {name}[One]");
        assert!(!reads(&["graph TD", &statement, "A", "end"]), "{name}");
    }
    // Unlike a node's identifier, a name is tested a scalar at a time: a letter outside the basic
    // plane may stand in it.
    assert!(reads(&["graph TD", "subgraph 𝔸[One]", "A", "end"]));
    assert!(!reads(&["graph TD", "𝔸"]));
}

#[test]
fn a_group_name_may_not_be_a_node_identifier() {
    // A plain title is the group's name; a node of that identifier, before or after, fails.
    assert!(!reads(&["graph TD", "subgraph A", "A", "end"]));
    assert!(!reads(&["graph TD", "A", "subgraph A", "end"]));
    assert!(!reads(&["graph TD", "subgraph A", "end", "B --> A"]));
    // A named group's name is its name, not its title.
    assert!(!reads(&[
        "graph TD",
        "subgraph key[One]",
        "B",
        "end",
        "key"
    ]));
    assert!(reads(&["graph TD", "subgraph key[One]", "One", "end"]));
    // A title that is no identifier cannot collide.
    assert!(reads(&["graph TD", "subgraph a b", "a", "b", "end"]));
}

#[test]
fn a_node_belongs_to_one_group() {
    assert!(!reads(&[
        "graph TD",
        "subgraph a",
        "A",
        "end",
        "subgraph b",
        "A",
        "end"
    ]));
    // Groups of one name are still two groups.
    assert!(!reads(&[
        "graph TD",
        "subgraph a",
        "A",
        "end",
        "subgraph a",
        "B --> A",
        "end"
    ]));
    // Outside any group a member is used freely.
    assert!(reads(&["graph TD", "subgraph a", "A", "end", "A --> B"]));
}

#[test]
fn group_names_spend_the_hidden_budget_with_the_labels() {
    // Seven hidden 16-cell names and one hidden 16-cell identifier: 128 cells.
    let mut statements = owned(&["graph"]);
    for n in 0..7 {
        statements.push(format!("subgraph {}[t]", long_id(n)));
        statements.push("end".to_owned());
    }
    statements.push(format!("{}[x]", long_id(7)));
    assert!(chart(&statements).is_some(), "128 cells");
    // A plain title and a name its title shows hide nothing.
    statements.extend(owned(&[
        "subgraph plain",
        "end",
        "subgraph shown[shown]",
        "end",
    ]));
    assert!(chart(&statements).is_some());
    statements.extend(owned(&["subgraph k[t]", "end"]));
    assert_eq!(chart(&statements), None, "129 cells");
    // A name wider than 16 cells cannot be hidden at all, though it may show itself.
    assert!(!reads(&[
        "graph",
        "A",
        "subgraph identifier1234567[t]",
        "end"
    ]));
    assert!(reads(&[
        "graph",
        "A",
        "subgraph identifier1234567[identifier1234567]",
        "end"
    ]));
}

#[test]
fn a_summary_names_the_final_labels_in_first_membership_order() {
    // B enters the group before A; both are renamed after it closes, B on two lines.
    let grouped = rows(&[
        "graph LR",
        "A --> B",
        "subgraph g[Pair]",
        "B --> A",
        "end",
        "A[Alpha]",
        "B[two<br>lines]",
    ]);
    let plain = rows(&[
        "graph LR",
        "A --> B",
        "B --> A",
        "A[Alpha]",
        "B[two<br>lines]",
    ]);
    assert_eq!(grouped.last().unwrap(), "subgraph Pair: two lines, Alpha");
    // Nothing is drawn around the members: the rows above the summary are the chart's own.
    assert_eq!(grouped[..grouped.len() - 1], plain);
}

#[test]
fn every_group_has_a_summary_row_in_declaration_order() {
    let drawn = rows(&[
        "graph TD",
        "subgraph b",
        "B",
        "end",
        "subgraph a",
        "end",
        "A",
        "subgraph b",
        "C",
        "end",
    ]);
    // Three boxes side by side, then one row a group; an empty group keeps the space after
    // its colon.
    assert_eq!(drawn.len(), 6);
    assert_eq!(
        drawn[3..],
        ["subgraph b: B", "subgraph a: ", "subgraph b: C"]
    );
}

#[test]
fn a_summary_wider_than_the_columns_keeps_the_source() {
    // The box is five cells wide, `subgraph wide: A` sixteen.
    let statements = ["graph TD", "subgraph wide", "A", "end"];
    assert_eq!(
        drawn(&statements, 16).unwrap(),
        ["┌───┐", "│ A │", "└───┘", "subgraph wide: A"]
    );
    assert_eq!(drawn(&statements, 15), None);
    // Through the reply: 18 columns offer 16 cells, 17 offer 15 and keep the whole fence.
    let fence = "Before\n```mermaid\ngraph TD\nsubgraph wide\nA\nend\n```\nAfter";
    let shown = super::super::rewrite(fence, 18, &super::super::diagram);
    assert!(shown.contains("\nsubgraph wide: A\n"), "{shown}");
    assert_eq!(
        super::super::rewrite(fence, 17, &super::super::diagram),
        fence
    );
}

#[test]
fn summary_rows_count_toward_the_300_rows() {
    // A box of three rows and `groups` empty groups.
    let fence = |groups: usize| {
        format!(
            "```mermaid\ngraph TD\nA\n{}```",
            "subgraph g\nend\n".repeat(groups)
        )
    };
    // 300 rows draw, between the label row and the closing ticks.
    let shown = super::super::rewrite(&fence(297), 120, &super::super::diagram);
    assert_eq!(shown.split('\n').count(), 302);
    assert!(shown.ends_with("subgraph g: \n```"), "{shown}");
    // 301 rows keep the source.
    let over = fence(298);
    assert_eq!(
        super::super::rewrite(&over, 120, &super::super::diagram),
        over
    );
}

#[test]
fn an_invalid_group_keeps_the_whole_fence() {
    for invalid in [
        "subgraph outer\nsubgraph inner\nend\nend",
        "end",
        "subgraph unclosed",
        "subgraph not-valid[Title]\nend",
        "subgraph A\nend",
        "subgraph g\nA\nend\nsubgraph g\nA\nend",
    ] {
        let fence = format!("Before\n```mermaid\ngraph TD\nA --> B --> A\n{invalid}\n```\nAfter");
        assert_eq!(
            super::super::rewrite(&fence, 80, &super::super::diagram),
            fence
        );
    }
}

/// Count centre matches between bent segments in one gap, separately at the
/// box ends and at the channel ends of returns (`xt`).
fn return_matches(placed: &layout::Layout) -> (usize, usize, usize) {
    use layout::Route::{In, Out};

    let mut boxes = 0;
    let mut channels = 0;
    let mut distinct = 0;
    let centre = |index: usize| placed.items[index].centre;
    for start in &placed.segments {
        if start.track.is_none() {
            continue;
        }
        for end in &placed.segments {
            if end.track.is_none() || start.gap != end.gap || centre(start.from) != centre(end.to) {
                continue;
            }
            distinct += usize::from(start.route == Out && end.route == In && start.to != end.from);
            boxes += usize::from(start.route == Out || end.route == In);
            channels += usize::from(start.route == In || end.route == Out);
        }
    }
    (boxes, channels, distinct)
}

#[test]
fn adjacent_self_links_meet_at_the_boxes_but_use_separate_channels() {
    // A's exit starts on the centre where B's entry ends in gap zero.
    // The entry must wait for the exit. Neither channel end matches (`xt`).
    let fence = "```mermaid\ngraph TD\nA --> A --> B --> B\n```";
    let shown = super::super::rewrite(fence, 80, &super::super::diagram);
    let expected = [
        "```mermaid · flowchart",
        "  ┌───┐",
        "  ▼   │",
        "┌───┐ │",
        "│ A │ │",
        "└─┬─┘ │",
        "  │   │",
        "  ├───┘",
        "  ├─────┐",
        "  ▼     │",
        "┌───┐   │",
        "│ B │   │",
        "└─┬─┘   │",
        "  │     │",
        "  └─────┘",
        "```",
    ];
    assert_eq!(shown, expected.join("\n"));
}

#[test]
fn generated_returns_and_groups_decline_or_fit_the_offered_columns() {
    use std::time::{Duration, Instant};

    let mut seed = 0x0095_2026_u32;
    let mut pick = |limit: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % limit
    };
    let directions = ["TD", "BT", "LR", "RL"];
    let arrows = ["-->", "==>", "-.->", "---", "-->|中|", "-- back -->"];
    let (mut drawn, mut grouped) = (0, 0);
    let (mut boxes, mut channels, mut distinct) = (0, 0, 0);
    let mut slowest = Duration::ZERO;
    for case in 0..3_040 {
        let direction = directions[case % directions.len()];
        let mut statements = vec![format!("graph {direction}")];
        let limits = case >= 3_000;
        let columns = if limits { 600 } else { case % 300 + 1 };
        if limits {
            // A chain of 200 nodes plus 201 more links, 400 pairs in all.
            statements.push(
                (0..200)
                    .map(|n| format!("N{n}"))
                    .collect::<Vec<_>>()
                    .join(" --> "),
            );
            if case < 3_020 {
                // 199 + 2 x 201 = 601 spans.
                statements.extend((0..200).map(|n| format!("N{n} --> N{}", n / 2)));
                statements.push("N199 --> N0".into());
            } else {
                // 199 + 2 x 197 + 100 + 101 + 102 + 104 = 1,000 spans.
                statements.extend((0..197).map(|n| format!("N{n} --> N{}", n / 2)));
                statements.extend([100, 101, 102, 104].map(|n| format!("N0 --> N{n}")));
            }
            let chart = chart(&statements).unwrap();
            assert_eq!((chart.nodes.len(), chart.links.len()), (200, 400));
        } else if case >= 2_000 {
            let arrow = arrows[pick(4)];
            statements.push(format!("A {arrow} A --> B {arrow} B"));
            match pick(8) {
                0 => statements.push("B --> A".into()),
                1 => statements.extend(owned(&["subgraph g", "A", "end"])),
                2 => statements.extend(owned(&["subgraph g[Title]", "B", "end"])),
                3 => statements.extend(owned(&["subgraph g", "end", "subgraph g", "end"])),
                4 => statements.extend(owned(&["subgraph g", "subgraph h", "end", "end"])),
                5 => statements.push("subgraph g".into()),
                6 => statements.push("B --> C --> A".into()),
                _ => statements.push("A --> C --> C".into()),
            }
        } else {
            let count = 1 + pick(12);
            let mut open = false;
            for _ in 0..pick(count * 3) + 1 {
                match pick(10) {
                    0 if !open => {
                        statements.push(format!("subgraph g{}", pick(3)));
                        open = true;
                    }
                    1 if open => {
                        statements.push("end".into());
                        open = false;
                    }
                    2 => statements.push(["subgraph x", "end", "subgraph G[Y]"][pick(3)].into()),
                    _ => {
                        let (from, to) = (pick(count), pick(count));
                        let arrow = arrows[pick(arrows.len())];
                        statements.push(format!("{from}[n{from}] {arrow} {to}"));
                    }
                }
            }
            if open && pick(4) > 0 {
                statements.push("end".into());
            }
        }
        let start = Instant::now();
        let result = diagram(&statements, columns);
        if limits {
            slowest = slowest.max(start.elapsed());
        }
        // The flow layout can exceed 300 rows (ticket 94's area tests).
        // The fence applies the height limit to all rows, summaries included.
        let rendered =
            super::super::render(&statements.join("\n"), columns, &super::super::diagram);
        assert_eq!(
            rendered.as_ref().map(|drawing| &drawing.rows),
            result.as_ref().filter(|rows| rows.len() <= 300),
            "case {case}"
        );
        if let Some(drawing) = rendered {
            assert!(drawing.rows.len() <= 300, "case {case}");
        }
        if let Some(graph) = chart(&statements) {
            for spacing in [layout::Spacing::Normal, layout::Spacing::Compact] {
                if let Ok(placed) = layout::layout(&graph, spacing, columns) {
                    let (at_box, at_channel, different) = return_matches(&placed);
                    boxes += at_box;
                    channels += at_channel;
                    distinct += different;
                }
            }
        }
        if let Some(rows) = result {
            drawn += 1;
            grouped += usize::from(statements.iter().any(|s| s.starts_with("subgraph")));
            for row in rows {
                assert!(
                    text::width(&row) <= columns,
                    "case {case} at {columns}: {row}"
                );
            }
        }
    }
    assert!(
        drawn > 0 && grouped > 0,
        "{drawn} drawings, {grouped} grouped"
    );
    eprintln!(
        "{drawn} drawings, {grouped} grouped, slowest of 40 calls at the limits: {slowest:?}"
    );
    eprintln!("{boxes} box matches, {channels} channel matches, {distinct} with two loops");
    assert!(boxes >= distinct && distinct > 0);
    assert_eq!(channels, 0);
}
