//! Flowcharts read and simple paths drawn (ticket 93; research/mermaid-fences.md, section 4).
//! Expected rows are worked out from the traced rules; where a recording shows the same chart
//! (`flow`, `twice`, `group` of fixtures/terminal/mermaid-fences-120x40.json) its rows are used.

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
    // `end` closes no group; a group is ticket 95's and keeps its source until then.
    assert!(!reads(&["graph", "A", "end"]));
    assert!(!reads(&["graph", "subgraph one", "A", "end"]));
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
}

#[test]
fn a_chart_beyond_a_simple_path_keeps_its_source_until_tickets_94_and_95() {
    assert!(drawn(&["graph LR", "A --> B"], 120).is_some());
    for statements in [
        &["graph LR", "A --> B & C"][..],
        &["graph LR", "A & B --> C"],
        &["graph LR", "A & B"],
        &["graph LR", "A", "B"],
        &["graph LR", "A --> B --> C", "A --> C"],
        &["graph LR", "A --> A"],
        &["graph LR", "A --> B --> A"],
        &["graph LR", "subgraph one", "A --> B", "end"],
    ] {
        assert_eq!(drawn(statements, 120), None, "{statements:?}");
    }
}

#[test]
fn a_flowchart_that_does_not_read_draws_nothing() {
    assert!(drawn(&["graph LR", "A --> B"], 120).is_some());
    assert_eq!(drawn(&["graph LR", "A -->"], 120), None);
    assert_eq!(drawn(&["graph LR", "A[x] y"], 120), None);
}
