//! Flowcharts placed (tickets 94 and 95; research/mermaid-fences.md, section 4, steps 1 to 9):
//! crossings, the ordering and centring sweeps, return channels, tracks, the gaps and the compact
//! retry. Expected values are worked out by hand from the traced rules; the recorded drawings
//! (`branch`, `compact`, `cycle`, `group`) are in `flow/tests.rs`.

use super::super::{chart, diagram, Link, Node};
use super::*;

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}

/// The flowchart of `statements`, which must read.
fn read(statements: &[&str]) -> Chart {
    chart(&owned(statements)).unwrap_or_else(|| panic!("{statements:?} does not read"))
}

/// The layout of `statements` at `spacing` with all the room it wants.
fn laid(statements: &[&str], spacing: Spacing) -> Layout {
    layout(&read(statements), spacing, 100_000)
        .unwrap_or_else(|refusal| panic!("{statements:?}: {refusal:?}"))
}

/// Each box's centre across the ranks, by node identifier.
fn centres(statements: &[&str], spacing: Spacing) -> Vec<(String, isize)> {
    let chart = read(statements);
    let layout = layout(&chart, spacing, 100_000).unwrap();
    layout
        .items
        .iter()
        .filter_map(|item| match item.kind {
            Kind::Box(node) => Some((chart.nodes[node].id.clone(), item.centre)),
            Kind::Crossing(_) | Kind::Channel(_) => None,
        })
        .collect()
}

fn named(pairs: &[(&str, isize)]) -> Vec<(String, isize)> {
    pairs
        .iter()
        .map(|(id, centre)| ((*id).to_owned(), *centre))
        .collect()
}

/// `count` node identifiers `prefix1` to `prefix<count>` joined by `&`.
fn set(prefix: &str, count: usize) -> String {
    (1..=count)
        .map(|n| format!("{prefix}{n}"))
        .collect::<Vec<_>>()
        .join(" & ")
}

// AC2: ranks by the longest path, crossings, labels and heads on the last segment.

#[test]
fn a_node_takes_the_rank_after_its_longest_path() {
    let layout = laid(&["graph LR", "A --> B --> C", "A --> C"], Spacing::Normal);
    let ranks: Vec<usize> = layout.items.iter().map(|item| item.rank).collect();
    // A, B, C, then the crossing of A --> C on rank 1.
    assert_eq!(ranks, [0, 1, 2, 1]);
    assert_eq!(layout.items[3].kind, Kind::Crossing(Stroke::Solid));
    let ends: Vec<(isize, usize, usize, bool)> = layout
        .segments
        .iter()
        .map(|segment| (segment.gap, segment.from, segment.to, segment.head))
        .collect();
    assert_eq!(
        ends,
        [
            (0, 0, 1, true),
            (1, 1, 2, true),
            (0, 0, 3, false),
            (1, 3, 2, true)
        ]
    );
}

#[test]
fn a_long_link_keeps_its_label_and_head_for_its_last_segment_and_its_stroke_throughout() {
    // A labelled link across ranks always ends at a join, which a fence cannot label (`Re`): the
    // chart is made here directly.
    let node = |id: &str| Node {
        id: id.to_owned(),
        label: vec![id.to_owned()],
        rounded: false,
    };
    let link = |from, to, label: &str, stroke| Link {
        from,
        to,
        label: label.to_owned(),
        stroke,
        head: true,
    };
    let chart = Chart {
        direction: Direction::Right,
        nodes: vec![node("A"), node("B"), node("C"), node("D")],
        links: vec![
            link(0, 1, "", Stroke::Solid),
            link(1, 2, "", Stroke::Solid),
            link(2, 3, "", Stroke::Solid),
            link(0, 3, "go", Stroke::Dotted),
            link(1, 3, "on", Stroke::Thick),
        ],
        groups: Vec::new(),
    };
    let mut items: Vec<Item> = (0..4)
        .map(|node| Item {
            kind: Kind::Box(node),
            ..Item::crossing(Stroke::Solid, 0)
        })
        .collect();
    let made = segments(&chart, &[0, 1, 2, 3], &[false; 5], &mut items);
    // Crossings are appended to the nodes in link order: items 4, 5 and 6.
    assert_eq!(
        items[4..],
        [
            Item::crossing(Stroke::Dotted, 1),
            Item::crossing(Stroke::Dotted, 2),
            Item::crossing(Stroke::Thick, 2),
        ]
    );
    let long: Vec<(isize, usize, usize, &str, bool, Stroke)> = made[3..]
        .iter()
        .map(|segment| {
            (
                segment.gap,
                segment.from,
                segment.to,
                segment.label.as_str(),
                segment.head,
                segment.stroke,
            )
        })
        .collect();
    let (first, second, third) = (4, 5, 6);
    assert_eq!(
        long,
        [
            (0, 0, first, "", false, Stroke::Dotted),
            (1, first, second, "", false, Stroke::Dotted),
            (2, second, 3, "go", true, Stroke::Dotted),
            (1, 1, third, "", false, Stroke::Thick),
            (2, third, 3, "on", true, Stroke::Thick),
        ]
    );
}

#[test]
fn only_self_links_and_links_back_to_the_active_path_return() {
    // D is complete when C reaches it. D -> A closes the first path, A -> B -> D.
    let chart = read(&[
        "graph LR",
        "A --> B --> D --> A",
        "A --> C --> D",
        "C --> C",
    ]);
    assert_eq!(returns(&chart), [false, false, true, false, false, true]);
}

#[test]
fn a_return_link_makes_no_segment() {
    let chart = read(&["graph LR", "A --> B"]);
    let mut items = Vec::new();
    assert!(segments(&chart, &[0, 1], &[true], &mut items).is_empty());
    assert!(items.is_empty());
}

#[test]
fn a_crossing_takes_its_ranks_whole_depth() {
    let layout = laid(
        &["graph TD", "A --> B[one<br>two<br>three] --> C", "A --> C"],
        Spacing::Normal,
    );
    let rank_one: Vec<(isize, isize)> = layout
        .items
        .iter()
        .filter(|item| item.rank == 1)
        .map(|item| (item.start, item.depth))
        .collect();
    // A is three rows, the gap after it a row, a track and a row: rank 1 starts at row 6 and is
    // five rows deep, for B and for the crossing beside it.
    assert_eq!(rank_one, [(6, 5), (6, 5)]);
    // A smaller box is centred in its rank's depth, the offset floored.
    let layout = laid(&["graph LR", "A --> B & C[wide]"], Spacing::Normal);
    let starts: Vec<(isize, isize)> = layout
        .items
        .iter()
        .map(|item| (item.start, item.depth))
        .collect();
    // A is five columns, the gap after it a column, a track of two and two columns: rank 1 starts
    // at 10 and is eight deep, B's five from 11.
    assert_eq!(starts, [(0, 5), (11, 5), (10, 8)]);
}

// AC3: the ordering and centring sweeps.

#[test]
fn ordering_sweeps_sort_by_the_mean_place_of_the_neighbours() {
    // 2 hangs under 1 and 3 under 0: going forward rank 1 becomes 3, 2.
    let mut ranks = vec![vec![0, 1], vec![2, 3]];
    let before = vec![vec![], vec![], vec![1], vec![0]];
    let after = vec![vec![3], vec![2], vec![], vec![]];
    order(&mut ranks, &before, &after);
    assert_eq!(ranks, [vec![0, 1], vec![3, 2]]);
    // Rank 0 is sorted going back only, by its successors' places: 2, over place 0, ties with 0
    // (no successor, place 0) and moves before 1.
    let mut ranks = vec![vec![0, 1, 2], vec![3]];
    let before = vec![vec![], vec![], vec![], vec![2]];
    let after = vec![vec![], vec![], vec![3], vec![]];
    order(&mut ranks, &before, &after);
    assert_eq!(ranks, [vec![0, 2, 1], vec![3]]);
}

#[test]
fn ordering_ties_keep_their_order() {
    for start in [vec![1, 2], vec![2, 1]] {
        let mut ranks = vec![vec![0], start.clone()];
        order(
            &mut ranks,
            &[vec![], vec![0], vec![0]],
            &[vec![1, 2], vec![], vec![]],
        );
        assert_eq!(ranks[1], start);
    }
    // A mean of 0.5 sorts between whole places.
    let mut ranks = vec![vec![0, 1], vec![2, 3, 4]];
    let before = vec![vec![], vec![], vec![1], vec![0, 1], vec![0]];
    let after = vec![vec![3, 4], vec![2, 3], vec![], vec![], vec![]];
    order(&mut ranks, &before, &after);
    assert_eq!(ranks[1], [4, 3, 2]);
}

#[test]
fn a_node_without_neighbours_keeps_its_place_as_its_key() {
    // 3 has no predecessor: its key is its place, 1, which ties with 2's and stays after it; 4's
    // predecessor is at place 0.
    let mut ranks = vec![vec![0, 1], vec![2, 3, 4]];
    let before = vec![vec![], vec![], vec![1], vec![], vec![0]];
    let after = vec![vec![4], vec![2], vec![], vec![], vec![]];
    order(&mut ranks, &before, &after);
    assert_eq!(ranks, [vec![0, 1], vec![4, 2, 3]]);
    // An isolated node has no rank to sort against.
    assert_eq!(
        centres(&["graph LR", "A --> B", "C"], Spacing::Normal),
        named(&[("A", 1), ("B", 1), ("C", 5)])
    );
}

#[test]
fn packing_meets_from_both_sides() {
    // Three slots of 3 a step of 4 apart, all wanting 10: from the left 10, 14, 18, from the
    // right 2, 6, 10.
    let mut centres = [0, 0, 0];
    pack(&[3, 3, 3], &mut centres, &[Some(10.0); 3], 1);
    assert_eq!(centres, [6, 10, 14]);
    // Room enough: each takes its target.
    let mut centres = [0, 0];
    pack(&[3, 3], &mut centres, &[Some(0.0), Some(9.0)], 1);
    assert_eq!(centres, [0, 9]);
    // A node without a target keeps its centre as its target.
    let mut centres = [7, 0];
    pack(&[3, 3], &mut centres, &[None, Some(20.0)], 1);
    assert_eq!(centres, [7, 20]);
    // Unequal slots: the step is half their sum, rounded up, plus the spacing.
    let mut centres = [0, 0];
    pack(&[4, 5], &mut centres, &[Some(0.0), Some(0.0)], 3);
    assert_eq!(apart(4, 5, 3), 8);
    assert_eq!(centres, [-4, 4]);
}

#[test]
fn targets_round_half_up_and_means_floor() {
    for (target, centre) in [(2.5, 3), (-2.5, -2), (1.49, 1), (-0.5, 0), (-1.5, -1)] {
        let mut centres = [99];
        pack(&[1], &mut centres, &[Some(target)], 0);
        assert_eq!(centres, [centre], "{target}");
    }
    // Packings of -1 and 0 from the right and 0 and 1 from the left: the mean of -1 and 0 floors
    // to -1.
    let mut centres = [0, 0];
    pack(&[1, 1], &mut centres, &[Some(0.0), Some(0.0)], 0);
    assert_eq!(centres, [-1, 0]);
}

#[test]
fn both_spacings_on_both_axes() {
    // Vertical: boxes of five columns, three cells apart or one.
    let pair = ["graph TD", "A & B"];
    assert_eq!(
        centres(&pair, Spacing::Normal),
        named(&[("A", 2), ("B", 10)])
    );
    assert_eq!(
        centres(&pair, Spacing::Compact),
        named(&[("A", 2), ("B", 8)])
    );
    // Horizontal: boxes of three rows, one cell apart or none.
    let pair = ["graph LR", "A & B"];
    assert_eq!(
        centres(&pair, Spacing::Normal),
        named(&[("A", 1), ("B", 5)])
    );
    assert_eq!(
        centres(&pair, Spacing::Compact),
        named(&[("A", 1), ("B", 4)])
    );
    assert_eq!(laid(&pair, Spacing::Compact).order_extent, 6);
}

#[test]
fn an_incoming_label_widens_a_vertical_slot_only() {
    let chart = ["graph TD", "A -->|a long label| B", "A --> C"];
    let layout = laid(&chart, Spacing::Normal);
    let slots: Vec<isize> = layout.items.iter().map(|item| item.slot).collect();
    assert_eq!(slots, [5, 14, 5]);
    // B wants 7 and C 20 from their slots of 14 and 5; A sits over their mean, normalised.
    assert_eq!(
        centres(&chart, Spacing::Normal),
        named(&[("A", 14), ("B", 7), ("C", 20)])
    );
    assert_eq!(layout.order_extent, 23);
    let across = ["graph LR", "A -->|a long label| B", "A --> C"];
    let slots: Vec<isize> = laid(&across, Spacing::Normal)
        .items
        .iter()
        .map(|item| item.slot)
        .collect();
    assert_eq!(slots, [3, 3, 3]);
}

#[test]
fn centres_are_normalised_to_start_at_zero_on_both_axes() {
    // Horizontal: B is packed to -1 and the crossing to 2 before everything moves by 2.
    let layout = laid(&["graph LR", "A --> B --> C", "A --> C"], Spacing::Normal);
    let centres: Vec<isize> = layout.items.iter().map(|item| item.centre).collect();
    assert_eq!(centres, [3, 1, 3, 4]);
    assert_eq!(layout.order_extent, 5);
    // Vertical: the same chart, slots of five and one.
    let layout = laid(&["graph TD", "A --> B --> C", "A --> C"], Spacing::Normal);
    let centres: Vec<isize> = layout.items.iter().map(|item| item.centre).collect();
    assert_eq!(centres, [5, 2, 5, 8]);
    assert_eq!(layout.order_extent, 9);
}

// AC4: tracks.

/// An item centred at `centre`.
fn at(centre: isize) -> Item {
    Item {
        centre,
        ..Item::crossing(Stroke::Solid, 0)
    }
}

/// A segment from item `from` to item `to` in gap 0.
fn segment(from: usize, to: usize) -> Segment {
    Segment {
        route: Route::Plain,
        gap: 0,
        from,
        to,
        stroke: Stroke::Solid,
        label: String::new(),
        head: true,
        track: None,
    }
}

/// The tracks `segments` take between items centred at `centres`, and each one's track.
fn tracked(centres: &[isize], pairs: &[(usize, usize)]) -> (Option<isize>, Vec<Option<isize>>) {
    let routed: Vec<(usize, usize, Route)> = pairs
        .iter()
        .map(|&(from, to)| (from, to, Route::Plain))
        .collect();
    tracked_as(centres, &routed)
}

/// [`tracked`] for segments of the routes given.
fn tracked_as(
    centres: &[isize],
    routed: &[(usize, usize, Route)],
) -> (Option<isize>, Vec<Option<isize>>) {
    let items: Vec<Item> = centres.iter().map(|&centre| at(centre)).collect();
    let mut segments: Vec<Segment> = routed
        .iter()
        .map(|&(from, to, route)| Segment {
            route,
            ..segment(from, to)
        })
        .collect();
    let members: Vec<usize> = (0..segments.len()).collect();
    let taken = tracks(&mut segments, &members, &items);
    (
        taken,
        segments.iter().map(|segment| segment.track).collect(),
    )
}

#[test]
fn a_straight_segment_takes_no_track() {
    assert_eq!(tracked(&[3, 3], &[(0, 1)]), (Some(0), vec![None]));
}

#[test]
fn segments_into_one_destination_share_a_track() {
    // 0 and 1 each have one bent exit, both to 2.
    assert_eq!(
        tracked(&[0, 4, 2], &[(0, 2), (1, 2)]),
        (Some(1), vec![Some(0), Some(0)])
    );
}

#[test]
fn a_source_with_several_bent_exits_keeps_them_on_one_track() {
    assert_eq!(
        tracked(&[2, 0, 4], &[(0, 1), (0, 2)]),
        (Some(1), vec![Some(0), Some(0)])
    );
    // With one exit straight, its bent one is grouped by its destination, with another source's.
    assert_eq!(
        tracked(&[2, 2, 0, 6], &[(0, 1), (0, 2), (3, 2)]),
        (Some(1), vec![None, Some(0), Some(0)])
    );
}

#[test]
fn groups_take_tracks_by_their_first_sources_centre() {
    // The group from centre 1 comes before the one from centre 5, whatever the segment order.
    assert_eq!(
        tracked(&[5, 9, 1, 3], &[(0, 1), (2, 3)]),
        (Some(2), vec![Some(1), Some(0)])
    );
}

#[test]
fn a_group_waits_for_one_that_starts_where_it_ends() {
    // 0 -> 1 ends on centre 10, where 2 -> 3 starts: 2 -> 3 takes the first track.
    assert_eq!(
        tracked(&[0, 10, 10, 20], &[(0, 1), (2, 3)]),
        (Some(2), vec![Some(1), Some(0)])
    );
}

#[test]
fn groups_that_wait_for_each_other_have_no_tracks() {
    assert_eq!(
        tracked(&[0, 10, 10, 0], &[(0, 1), (2, 3)]),
        (None, vec![None, None])
    );
}

/// `A` to 63 nodes, one straight under it, and `Z` straight to `Y`, with `extra` more links
/// from `Z` in the same gap.
fn fan(extra: usize) -> Vec<String> {
    let mut statements = owned(&["graph LR", &format!("A --> {}", set("B", 63)), "Z --> Y"]);
    statements.extend((1..=extra).map(|n| format!("Z --> X{n}")));
    statements
}

#[test]
fn a_gap_holds_64_segments_with_its_straight_ones_and_not_65() {
    let chart = chart(&fan(0)).unwrap();
    let layout = layout(&chart, Spacing::Normal, 100_000).unwrap();
    let gap: Vec<&Segment> = layout.segments.iter().filter(|s| s.gap == 0).collect();
    assert_eq!(gap.len(), 64);
    let straight = gap.iter().filter(|s| s.track.is_none()).count();
    assert!(straight > 0, "{straight} straight");
    assert!(diagram(&fan(0), 100_000).is_some());
    let past = chart_of(&fan(1));
    assert_eq!(layout_refusal(&past), Some(Refusal::Unfit));
    assert_eq!(diagram(&fan(1), 100_000), None);
}

fn chart_of(statements: &[String]) -> Chart {
    chart(statements).unwrap()
}

fn layout_refusal(chart: &Chart) -> Option<Refusal> {
    layout(chart, Spacing::Normal, 100_000).err()
}

/// `count` sources, each with two bent links: `count` groups in gap 0.
fn forks(count: usize) -> Vec<String> {
    let mut statements = owned(&["graph LR"]);
    statements.extend((1..=count).map(|n| format!("A{n} --> B{n} & C{n}")));
    statements
}

#[test]
fn a_gap_holds_24_groups_and_not_25() {
    let layout = layout(&chart_of(&forks(24)), Spacing::Normal, 100_000).unwrap();
    assert_eq!(
        layout.gaps[&0].label_start,
        layout.gaps[&0].start + 1 + 24 * 2
    );
    assert!(diagram(&forks(24), 100_000).is_some());
    assert_eq!(layout_refusal(&chart_of(&forks(25))), Some(Refusal::Unfit));
    assert_eq!(diagram(&forks(25), 100_000), None);
}

// AC5: gaps, widths, the compact retry.

#[test]
fn a_gap_is_its_tracks_then_its_label_band() {
    // Horizontal: two columns a track, a label band of its widest label plus two.
    let layout = laid(&["graph LR", "A -->|yes| B", "A --> C"], Spacing::Normal);
    assert_eq!(
        layout.gaps[&0],
        Gap {
            start: 5,
            label_start: 8,
            label_size: 5,
            stride: 2
        }
    );
    assert_eq!(layout.rank_extent, 20);
    // Vertical: a row a track and one row of labels.
    let layout = laid(&["graph TD", "A -->|yes| B", "A --> C"], Spacing::Normal);
    assert_eq!(
        layout.gaps[&0],
        Gap {
            start: 3,
            label_start: 5,
            label_size: 1,
            stride: 1
        }
    );
    assert_eq!(layout.rank_extent, 10);
    // No gap before the first rank or after the last without return links.
    assert_eq!(layout.gaps.keys().copied().collect::<Vec<_>>(), [0]);
}

#[test]
fn a_layout_too_wide_before_it_is_done_says_so() {
    let chart = read(&["graph TD", "A & B"]);
    assert_eq!(
        layout(&chart, Spacing::Normal, 12).err(),
        Some(Refusal::TooWide)
    );
    assert_eq!(
        layout(&chart, Spacing::Normal, 13).unwrap().order_extent,
        13
    );
    // Horizontal: checked at each gap, after the rank before it; the last rank is not.
    let chart = read(&["graph LR", "A --> B"]);
    assert_eq!(
        layout(&chart, Spacing::Normal, 4).err(),
        Some(Refusal::TooWide)
    );
    assert_eq!(layout(&chart, Spacing::Normal, 5).unwrap().rank_extent, 13);
}

#[test]
fn an_unfit_layout_is_not_retried() {
    let mut tried = Vec::new();
    let fitted = fit(100, |spacing| {
        tried.push(spacing);
        Err(Refusal::Unfit)
    });
    assert!(fitted.is_none());
    assert_eq!(tried, [Spacing::Normal]);
}

#[test]
fn a_layout_too_wide_early_or_at_the_end_is_retried_compact() {
    let mut tried = Vec::new();
    assert!(fit(100, |spacing| {
        tried.push(spacing);
        Err(Refusal::TooWide)
    })
    .is_none());
    assert_eq!(tried, [Spacing::Normal, Spacing::Compact]);
    // Too wide at the end: 13 columns for 12.
    let chart = read(&["graph LR", "A --> B"]);
    let mut tried = Vec::new();
    assert!(fit(12, |spacing| {
        tried.push(spacing);
        layout(&chart, spacing, 12)
    })
    .is_none());
    assert_eq!(tried, [Spacing::Normal, Spacing::Compact]);
    // Compact fits where normal does not: 13 columns, 15 at normal spacing.
    let chart = read(&["graph TD", "A[aa] & B[aa]"]);
    let fitted = fit(13, |spacing| layout(&chart, spacing, 13)).unwrap();
    assert_eq!(fitted.order_extent, 13);
}

/// Two boxes side by side, `width` columns each and `rows` rows: `width` - 4 Zs, and `rows` - 3
/// more lines.
fn tall_pair(width: usize, rows: usize) -> Vec<String> {
    let label = format!("{}{}", "Z".repeat(width - 4), "<br>x".repeat(rows - 3));
    owned(&["graph TD", &format!("A[{label}] & B[{label}]")])
}

#[test]
fn fit_retries_at_400001_cells_and_accepts_exactly_400000() {
    // Exercise the area test independently of painting. A one-row grid reaches both products.
    let mut tried = Vec::new();
    let fitted = fit(400_001, |spacing| {
        tried.push(spacing);
        let mut drawing = laid(&["graph TD", "A"], spacing);
        drawing.rank_extent = 1;
        drawing.order_extent = match spacing {
            Spacing::Normal => 400_001,
            Spacing::Compact => 400_000,
        };
        Ok(drawing)
    });
    assert_eq!(tried, [Spacing::Normal, Spacing::Compact]);
    assert_eq!(fitted.unwrap().size(), Some((400_000, 1)));
}

#[test]
fn a_drawing_over_400000_cells_is_retried_compact_before_its_grid_is_made() {
    // 803 columns by 499 rows is 400,697 cells at normal spacing; 801 by 499 is 399,699 compact.
    let rows = diagram(&tall_pair(400, 499), 100_000).unwrap();
    assert_eq!(rows.len(), 499);
    assert_eq!(text::width(&rows[0]), 801);
    // 801 by 500 is 400,500 cells even compact.
    assert_eq!(diagram(&tall_pair(400, 500), 100_000), None);
    // Exactly 400,000 cells draw at normal spacing: 625 columns by 640 rows. One row more is
    // 400,625 cells, drawn compact in 623 columns.
    let rows = diagram(&tall_pair(311, 640), 100_000).unwrap();
    assert_eq!((rows.len(), text::width(&rows[0])), (640, 625));
    let rows = diagram(&tall_pair(311, 641), 100_000).unwrap();
    assert_eq!((rows.len(), text::width(&rows[0])), (641, 623));
}

// Ticket 95: return links.

/// Each return channel's centre, with the identifiers of the source and the target of the link it
/// carries, in item order.
fn channels(chart: &Chart, layout: &Layout) -> Vec<(isize, String, String)> {
    let id = |item: usize| match layout.items[item].kind {
        Kind::Box(node) => chart.nodes[node].id.clone(),
        other => panic!("{other:?}"),
    };
    layout
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item.kind, Kind::Channel(_)))
        .map(|(channel, item)| {
            let out = layout
                .segments
                .iter()
                .find(|s| s.route == Route::Out && s.to == channel);
            let entry = layout
                .segments
                .iter()
                .find(|s| s.route == Route::In && s.from == channel);
            (item.centre, id(out.unwrap().from), id(entry.unwrap().to))
        })
        .collect()
}

#[test]
fn return_channels_are_ordered_by_rank_difference_and_ties_keep_link_order() {
    // C --> A is read before C --> C, and spans two ranks against none: C --> C takes the channel
    // next to the boxes, two cells past them.
    let chart = read(&["graph TD", "A --> B --> C --> A", "C --> C"]);
    let laid = layout(&chart, Spacing::Normal, 100_000).unwrap();
    assert_eq!(
        channels(&chart, &laid),
        [(6, "C".into(), "C".into()), (8, "C".into(), "A".into())]
    );
    assert_eq!(laid.order_extent, 9);
    // Two returns of one rank each keep the order of their links.
    for (statements, first, second) in [
        (["graph TD", "A --> B --> A", "C --> D --> C"], "B", "D"),
        (["graph TD", "C --> D --> C", "A --> B --> A"], "D", "B"),
    ] {
        let chart = read(&statements);
        let laid = layout(&chart, Spacing::Normal, 100_000).unwrap();
        let sources: Vec<String> = channels(&chart, &laid)
            .into_iter()
            .map(|(_, source, _)| source)
            .collect();
        assert_eq!(sources, [first, second], "{statements:?}");
    }
}

#[test]
fn a_return_leaves_after_its_source_and_enters_before_its_target() {
    // B --> A leaves in the gap after B's rank and enters in the gap before A's: both outside
    // the ranks, each with its own track.
    let laid = laid(&["graph TD", "A --> B --> A"], Spacing::Normal);
    let routes: Vec<(Route, isize, Option<isize>)> = laid
        .segments
        .iter()
        .map(|segment| (segment.route, segment.gap, segment.track))
        .collect();
    assert_eq!(
        routes,
        [
            (Route::Plain, 0, None),
            (Route::Out, 1, Some(0)),
            (Route::In, -1, Some(0))
        ]
    );
    let gap = |start, label_start| Gap {
        start,
        label_start,
        label_size: 0,
        stride: 1,
    };
    // Before the first rank the gap starts a row early; after the last it ends at its labels.
    assert_eq!(
        laid.gaps.clone().into_iter().collect::<Vec<_>>(),
        [(-1, gap(-1, 1)), (0, gap(5, 6)), (1, gap(10, 12))]
    );
    assert_eq!((laid.rank_extent, laid.order_extent), (12, 7));
}

#[test]
fn a_return_takes_a_track_beside_forward_links_by_its_sources_centre() {
    // A --> B and A --> C share a track from A; C's self link enters in the same gap from its
    // channel, past every box, and takes the next track; it leaves in the gap after C alone.
    let chart = read(&["graph LR", "A --> B", "A --> C", "C --> C"]);
    let laid = layout(&chart, Spacing::Normal, 100_000).unwrap();
    assert_eq!(
        centres(
            &["graph LR", "A --> B", "A --> C", "C --> C"],
            Spacing::Normal
        ),
        named(&[("A", 3), ("B", 1), ("C", 5)])
    );
    assert_eq!(channels(&chart, &laid), [(8, "C".into(), "C".into())]);
    let tracks: Vec<(Route, isize, Option<isize>)> = laid
        .segments
        .iter()
        .map(|segment| (segment.route, segment.gap, segment.track))
        .collect();
    assert_eq!(
        tracks,
        [
            (Route::Plain, 0, Some(0)),
            (Route::Plain, 0, Some(0)),
            (Route::Out, 1, Some(0)),
            (Route::In, 0, Some(1))
        ]
    );
    assert_eq!(laid.gaps[&0].label_start, laid.gaps[&0].start + 1 + 2 * 2);
}

#[test]
fn a_loop_entry_or_exit_does_not_make_a_group_wait() {
    // 0 -> 1 ends on centre 10, where 2 -> 3 starts: plain, 2 -> 3 takes the first track.
    let plain = [(0, 1, Route::Plain), (2, 3, Route::Plain)];
    assert_eq!(
        tracked_as(&[0, 10, 10, 20], &plain),
        (Some(2), vec![Some(1), Some(0)])
    );
    // Not when the segment ending there leaves for a channel, nor when the one starting there
    // enters from one: the groups keep their order by source centre.
    for routed in [
        [(0, 1, Route::Out), (2, 3, Route::Plain)],
        [(0, 1, Route::Plain), (2, 3, Route::In)],
    ] {
        assert_eq!(
            tracked_as(&[0, 10, 10, 20], &routed),
            (Some(2), vec![Some(0), Some(1)]),
            "{routed:?}"
        );
    }
    // Two groups that would wait for each other: only the wait the exceptions leave counts.
    assert_eq!(
        tracked_as(&[0, 10, 10, 0], &[(0, 1, Route::Out), (2, 3, Route::In)]),
        (Some(2), vec![Some(0), Some(1)])
    );
    assert_eq!(
        tracked_as(&[0, 10, 10, 0], &[(0, 1, Route::In), (2, 3, Route::Out)]),
        (Some(2), vec![Some(1), Some(0)])
    );
}

#[test]
fn return_channels_widen_a_vertical_layout_before_its_gaps() {
    let chart = read(&["graph TD", "A --> A"]);
    assert_eq!(
        layout(&chart, Spacing::Normal, 6).err(),
        Some(Refusal::TooWide)
    );
    assert_eq!(layout(&chart, Spacing::Normal, 7).unwrap().order_extent, 7);
}
