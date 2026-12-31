//! A flowchart placed and painted (research/mermaid-fences.md, section 4, "Placement and
//! routing": `Re`, `Oe`, `ht`, `De`, `pe`, `gt`, `xt`, `_e`, `O` and `Ft`). Nodes are ranked by
//! the longest path to them, a link across ranks passes a crossing at each rank between, the
//! ranks are ordered and centred by four sweeps each, each return link runs through a channel of
//! its own beside the ranks, the links between two ranks share tracks in the gap, and a drawing too
//! wide at normal spacing is tried once more at compact spacing.

use std::collections::BTreeMap;

use super::super::canvas::{self, Area, Canvas, Point, Stroke};
use super::super::{signed, text};
use super::{Chart, Direction};

/// The most ranks all links may span together, a return link counted as two (`ft`).
const MAX_SPANS: usize = 1_000;
/// The most link segments one gap may hold, straight ones included (`pt`).
const MAX_SEGMENTS: usize = 64;
/// The most groups of bent segments one gap may hold (`mt`).
const MAX_GROUPS: usize = 24;

/// The room kept between neighbours of a rank, on top of half of each one's slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spacing {
    /// Three cells across vertical ranks, one across horizontal ones.
    Normal,
    /// One cell across vertical ranks, none across horizontal ones: the retry of a drawing too
    /// wide or too large at normal spacing (`_e`).
    Compact,
}

impl Spacing {
    fn cells(self, vertical: bool) -> isize {
        match (self, vertical) {
            (Spacing::Normal, true) => 3,
            (Spacing::Compact, true) => 1,
            (Spacing::Normal, false) => 1,
            (Spacing::Compact, false) => 0,
        }
    }
}

/// Why a flowchart was not laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// It grew wider than the columns offered before it was done: compact spacing may fit.
    TooWide,
    /// Its shape cannot be drawn (a labelled join, too many spans, segments or groups in a gap,
    /// no track order): no spacing helps.
    Unfit,
}

/// What stands on a rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// The box of the chart's node at this index.
    Box(usize),
    /// A link passing the rank, stroked as the link is.
    Crossing(Stroke),
    /// The channel of a return link beside the ranks, stroked as the link is.
    Channel(Stroke),
}

/// A box or a crossing on its rank, or a channel beside the ranks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Item {
    pub(super) kind: Kind,
    /// Its rank; a channel stands on none, and its rank is not read.
    pub(super) rank: usize,
    /// Its centre across the ranks.
    pub(super) centre: isize,
    /// Its size across the ranks.
    pub(super) breadth: isize,
    /// The room it takes across the ranks: its breadth, widened in a vertical layout for the
    /// label of the link into it.
    pub(super) slot: isize,
    /// Its size along the ranks; a crossing takes its rank's.
    pub(super) depth: isize,
    /// Its first cell along the ranks.
    pub(super) start: isize,
}

impl Item {
    fn crossing(stroke: Stroke, rank: usize) -> Item {
        Item {
            kind: Kind::Crossing(stroke),
            rank,
            centre: 0,
            breadth: 1,
            slot: 1,
            depth: 0,
            start: 0,
        }
    }

    /// The channel of a return link stroked `stroke`, centred at `centre` past the ranks' items.
    fn channel(stroke: Stroke, centre: isize) -> Item {
        Item {
            kind: Kind::Channel(stroke),
            centre,
            ..Item::crossing(stroke, 0)
        }
    }
}

/// Which part of its link a segment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Route {
    /// A forward link's part between two neighbouring ranks.
    Plain,
    /// A return link leaving its source for its channel, in the gap after the source's rank.
    Out,
    /// A return link entering its target from its channel, in the gap before the target's rank.
    In,
}

/// A link's part between two neighbouring ranks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Segment {
    /// Whether it is a forward link's or a return link's exit or entry.
    pub(super) route: Route,
    /// The gap it crosses: the one after rank `gap`.
    pub(super) gap: isize,
    /// The item it leaves and the one it reaches, by index.
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) stroke: Stroke,
    /// Its link's label on the link's last segment, else empty.
    pub(super) label: String,
    /// Whether it ends in its link's arrowhead: on the last segment only.
    pub(super) head: bool,
    /// The track it turns on in its gap; `None` when it runs straight.
    pub(super) track: Option<isize>,
}

/// The room between a rank and the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Gap {
    /// Its cell before the first track, along the ranks.
    pub(super) start: isize,
    /// Where its labels go along the ranks.
    pub(super) label_start: isize,
    /// The cells its labels take along the ranks.
    pub(super) label_size: isize,
    /// The cells from one track to the next.
    pub(super) stride: isize,
}

/// A flowchart laid out (`Re`): its boxes and crossings, its segments with their tracks, its gaps
/// from -1 (before the first rank) on, and its size along and across the ranks.
#[derive(Debug)]
pub(super) struct Layout {
    pub(super) vertical: bool,
    pub(super) flipped: bool,
    pub(super) items: Vec<Item>,
    pub(super) segments: Vec<Segment>,
    pub(super) gaps: BTreeMap<isize, Gap>,
    pub(super) rank_extent: isize,
    pub(super) order_extent: isize,
}

impl Layout {
    /// The cell at `rank` along the ranks and `order` across them (`O`): the ranks reflected for
    /// `BT` and `RL`, down the rows when vertical and along the columns otherwise.
    pub(super) fn at(&self, rank: isize, order: isize) -> Point {
        let rank = match self.flipped {
            true => self.rank_extent - 1 - rank,
            false => rank,
        };
        match self.vertical {
            true => Point { x: order, y: rank },
            false => Point { x: rank, y: order },
        }
    }

    /// The drawing's columns and rows.
    fn size(&self) -> Option<(usize, usize)> {
        let along = usize::try_from(self.rank_extent).ok()?;
        let across = usize::try_from(self.order_extent).ok()?;
        Some(match self.vertical {
            true => (across, along),
            false => (along, across),
        })
    }
}

/// Marks each link that closes a cycle in a depth-first walk from `node` in insertion order
/// (`Oe`): a link to a node on the walk's path. `state` is 0 unseen, 1 on the path, 2 done.
fn mark_returns(
    node: usize,
    outgoing: &[Vec<usize>],
    chart: &Chart,
    state: &mut [u8],
    returns: &mut [bool],
) {
    if state[node] != 0 {
        return;
    }
    state[node] = 1;
    for &link in &outgoing[node] {
        let to = chart.links[link].to;
        if state[to] == 1 {
            returns[link] = true;
        } else {
            mark_returns(to, outgoing, chart, state, returns);
        }
    }
    state[node] = 2;
}

/// Whether each link of `chart` returns: a self link, or one that closes a cycle (`Oe`).
fn returns(chart: &Chart) -> Vec<bool> {
    let count = chart.nodes.len();
    let mut outgoing = vec![Vec::new(); count];
    for (index, link) in chart.links.iter().enumerate() {
        outgoing[link.from].push(index);
    }
    let mut returns: Vec<bool> = chart
        .links
        .iter()
        .map(|link| link.from == link.to)
        .collect();
    let mut state = vec![0; count];
    for node in 0..count {
        mark_returns(node, &outgoing, chart, &mut state, &mut returns);
    }
    returns
}

/// Each node's rank (`ht`): one more than the highest rank of the nodes linking to it, the
/// nodes no link reaches first, in insertion order.
fn ranks(count: usize, links: &[(usize, usize)]) -> Vec<usize> {
    let mut rank = vec![0; count];
    let mut waiting = vec![0_usize; count];
    let mut next = vec![Vec::new(); count];
    for &(from, to) in links {
        waiting[to] += 1;
        next[from].push(to);
    }
    let mut queue: Vec<usize> = (0..count).filter(|&node| waiting[node] == 0).collect();
    let mut at = 0;
    while let Some(&node) = queue.get(at) {
        for &to in &next[node] {
            rank[to] = rank[to].max(rank[node] + 1);
            waiting[to] -= 1;
            if waiting[to] == 0 {
                queue.push(to);
            }
        }
        at += 1;
    }
    rank
}

/// The segments of the links of `chart` that do not return, in link order (`Re`, step 2): one
/// for each gap a link crosses, a crossing appended to `items` at each rank it passes, its label
/// and head on its last segment only and its stroke on all of them.
fn segments(
    chart: &Chart,
    rank: &[usize],
    returns: &[bool],
    items: &mut Vec<Item>,
) -> Vec<Segment> {
    let mut segments = Vec::new();
    for (link, _) in chart.links.iter().zip(returns).filter(|(_, &back)| !back) {
        let last = rank[link.to];
        let mut from = link.from;
        for at in rank[link.from] + 1..=last {
            let end = at == last;
            let to = match end {
                true => link.to,
                false => {
                    items.push(Item::crossing(link.stroke, at));
                    items.len() - 1
                }
            };
            segments.push(Segment {
                route: Route::Plain,
                gap: signed(at - 1),
                from,
                to,
                stroke: link.stroke,
                label: match end {
                    true => link.label.clone(),
                    false => String::new(),
                },
                head: link.head && end,
                track: None,
            });
            from = to;
        }
    }
    segments
}

/// The mean of `values`, `None` for none (`De`).
fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0_u32), |(sum, count), value| (sum + value, count + 1));
    (count > 0).then(|| sum / f64::from(count))
}

/// Four ordering sweeps over `ranks` (`Re`, step 3), forward, backward, forward, backward, each
/// starting past the boundary rank: each rank is sorted, stably, by the mean place its
/// neighbours (`before` going forward, `after` going back) hold in the rank just visited, a
/// node without neighbours keeping its own place as its key.
fn order(ranks: &mut [Vec<usize>], before: &[Vec<usize>], after: &[Vec<usize>]) {
    let mut place = vec![0_usize; before.len()];
    for sweep in 0..4 {
        let forward = sweep % 2 == 0;
        for step in 1..ranks.len() {
            let (at, visited) = match forward {
                true => (step, step - 1),
                false => (ranks.len() - 1 - step, ranks.len() - step),
            };
            for (index, &item) in ranks[visited].iter().enumerate() {
                place[item] = index;
            }
            let neighbours = if forward { before } else { after };
            let mut keyed: Vec<(f64, usize)> = ranks[at]
                .iter()
                .enumerate()
                .map(|(index, &item)| {
                    let key = mean(neighbours[item].iter().map(|&other| place[other] as f64));
                    (key.unwrap_or(index as f64), item)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            ranks[at] = keyed.into_iter().map(|(_, item)| item).collect();
        }
    }
}

/// How far apart the centres of neighbours with slots `left` and `right` must be (`pe`).
fn apart(left: isize, right: isize, spacing: isize) -> isize {
    (left + right + 1).div_euclid(2) + spacing
}

/// `value` rounded to the nearest whole cell, a half toward positive infinity (`Math.round`).
fn round(value: f64) -> isize {
    (value + 0.5).floor() as isize
}

/// One rank's centres moved toward `targets` (`gt`): each target, or the centre itself without
/// one, rounded; packed from the left, each at least [`apart`] after the one before; packed from
/// the right, each at least that far before the one after; and each set to the floor of the mean
/// of its two packings.
fn pack(slots: &[isize], centres: &mut [isize], targets: &[Option<f64>], spacing: isize) {
    let wanted: Vec<isize> = targets
        .iter()
        .zip(centres.iter())
        .map(|(target, &centre)| target.map_or(centre, round))
        .collect();
    let count = wanted.len();
    let mut left = wanted.clone();
    for index in 1..count {
        let least = left[index - 1] + apart(slots[index - 1], slots[index], spacing);
        left[index] = left[index].max(least);
    }
    let mut right = wanted;
    for index in (0..count.saturating_sub(1)).rev() {
        let most = right[index + 1] - apart(slots[index], slots[index + 1], spacing);
        right[index] = right[index].min(most);
    }
    for (centre, (left, right)) in centres.iter_mut().zip(left.into_iter().zip(right)) {
        *centre = (left + right).div_euclid(2);
    }
}

/// What a bent segment's group is keyed by: its target when its source has no other bent
/// segment in the gap, else its source.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    To(usize),
    From(usize),
}

/// The tracks of the segments `members` of one gap (`xt`, step 6), or `None` when they cannot
/// share them. A straight segment (source and target on one centre) takes none. The bent ones
/// are grouped by [`Group`], at most [`MAX_GROUPS`] groups, ordered stably by the centre of their
/// first segment's source; the first group that waits for no other takes the next track, from
/// zero. A group waits while a segment of another starts on the centre one of its own ends on,
/// unless that segment enters from a channel or its own leaves for one. Returns the number of
/// tracks taken.
fn tracks(segments: &mut [Segment], members: &[usize], items: &[Item]) -> Option<isize> {
    let centre = |item: usize| items[item].centre;
    let bent: Vec<usize> = members
        .iter()
        .copied()
        .filter(|&at| centre(segments[at].from) != centre(segments[at].to))
        .collect();
    let exits = |from: usize| bent.iter().filter(|&&at| segments[at].from == from).count();
    let mut groups: Vec<(Group, Vec<usize>)> = Vec::new();
    for &at in &bent {
        let segment = &segments[at];
        let key = match exits(segment.from) {
            1 => Group::To(segment.to),
            _ => Group::From(segment.from),
        };
        match groups.iter_mut().find(|(other, _)| *other == key) {
            Some((_, group)) => group.push(at),
            None => groups.push((key, vec![at])),
        }
    }
    if groups.len() > MAX_GROUPS {
        return None;
    }
    let mut groups: Vec<Vec<usize>> = groups.into_iter().map(|(_, group)| group).collect();
    groups.sort_by_key(|group| centre(segments[group[0]].from));
    let mut track = 0;
    while !groups.is_empty() {
        let waits = |own: &[usize], other: &[usize]| {
            other.iter().any(|&starts| {
                own.iter().any(|&ends| {
                    centre(segments[starts].from) == centre(segments[ends].to)
                        && segments[starts].route != Route::In
                        && segments[ends].route != Route::Out
                })
            })
        };
        let ready = (0..groups.len()).find(|&index| {
            groups
                .iter()
                .enumerate()
                .all(|(other, group)| other == index || !waits(&groups[index], group))
        })?;
        for at in groups.remove(ready) {
            segments[at].track = Some(track);
        }
        track += 1;
    }
    Some(track)
}

/// The layout of `chart` at `spacing` within `budget` columns (`Re`, section 4, steps 1 to 7).
/// Each return link takes a channel past the ranks' items, two cells further out than the one
/// before, the links spanning fewest ranks nearest and ties in link order; it leaves its source
/// in the gap after the source's rank and enters its target in the gap before the target's, gaps
/// that may lie outside the first and the last rank. It is [`Refusal::Unfit`] for a labelled link
/// into a node with more than one link in, more than [`MAX_SPANS`] ranks spanned, a gap of more
/// than [`MAX_SEGMENTS`] segments or tracks that cannot be ordered; [`Refusal::TooWide`] when a
/// vertical layout, its channels included, is wider than `budget` across its ranks, or a
/// horizontal one gets wider along them before its last gap.
#[expect(
    clippy::cognitive_complexity,
    reason = "The numbered steps of the comparator's flow layout, from ranks to return channels, all work on the ranks and items built here."
)]
pub(super) fn layout(chart: &Chart, spacing: Spacing, budget: usize) -> Result<Layout, Refusal> {
    let vertical = matches!(chart.direction, Direction::Down | Direction::Up);
    let count = chart.nodes.len();
    let returns = returns(chart);
    let forward: Vec<(usize, usize)> = chart
        .links
        .iter()
        .zip(&returns)
        .filter(|(_, &back)| !back)
        .map(|(link, _)| (link.from, link.to))
        .collect();
    let rank = ranks(count, &forward);
    let mut incoming = vec![0_usize; count];
    let mut labels = vec![""; count];
    for link in &chart.links {
        incoming[link.to] += 1;
        if !link.label.is_empty() {
            labels[link.to] = &link.label;
        }
    }
    if (0..count).any(|node| !labels[node].is_empty() && incoming[node] > 1) {
        return Err(Refusal::Unfit);
    }
    let mut items: Vec<Item> = chart
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let (width, height) = canvas::box_size(&node.label);
            let (breadth, depth) = match vertical {
                true => (signed(width), signed(height)),
                false => (signed(height), signed(width)),
            };
            let slot = match labels[index] {
                label if vertical && !label.is_empty() => {
                    breadth.max(signed(text::width(label)) + 2)
                }
                _ => breadth,
            };
            Item {
                kind: Kind::Box(index),
                rank: rank[index],
                centre: 0,
                breadth,
                slot,
                depth,
                start: 0,
            }
        })
        .collect();
    let spans: usize = chart
        .links
        .iter()
        .zip(&returns)
        .map(|(link, &back)| match back {
            true => 2,
            false => rank[link.to] - rank[link.from],
        })
        .sum();
    if spans > MAX_SPANS {
        return Err(Refusal::Unfit);
    }
    let mut segments = segments(chart, &rank, &returns, &mut items);
    let mut ranked: Vec<Vec<usize>> =
        vec![Vec::new(); rank.iter().max().map_or(0, |last| last + 1)];
    for (index, item) in items.iter().enumerate() {
        ranked[item.rank].push(index);
    }
    let mut before = vec![Vec::new(); items.len()];
    let mut after = vec![Vec::new(); items.len()];
    for segment in &segments {
        before[segment.to].push(segment.from);
        after[segment.from].push(segment.to);
    }
    order(&mut ranked, &before, &after);
    let space = spacing.cells(vertical);
    for members in &ranked {
        let mut previous: Option<usize> = None;
        for &item in members {
            items[item].centre = match previous {
                Some(left) => items[left].centre + apart(items[left].slot, items[item].slot, space),
                None => items[item].slot / 2,
            };
            previous = Some(item);
        }
    }
    for sweep in 0..4 {
        let forward = sweep % 2 == 0;
        for step in 1..ranked.len() {
            let at = match forward {
                true => step,
                false => ranked.len() - 1 - step,
            };
            let neighbours = if forward { &before } else { &after };
            let members = &ranked[at];
            let targets: Vec<Option<f64>> = members
                .iter()
                .map(|&item| {
                    mean(
                        neighbours[item]
                            .iter()
                            .map(|&other| items[other].centre as f64),
                    )
                })
                .collect();
            let slots: Vec<isize> = members.iter().map(|&item| items[item].slot).collect();
            let mut centres: Vec<isize> = members.iter().map(|&item| items[item].centre).collect();
            pack(&slots, &mut centres, &targets, space);
            for (&item, centre) in members.iter().zip(centres) {
                items[item].centre = centre;
            }
        }
    }
    let shift = items
        .iter()
        .map(|item| item.centre - item.slot / 2)
        .min()
        .unwrap_or(0);
    for item in &mut items {
        item.centre -= shift;
    }
    let mut order_extent = items
        .iter()
        .map(|item| item.centre - item.slot / 2 + item.slot)
        .max()
        .unwrap_or(0);
    let mut loops: Vec<usize> = (0..chart.links.len()).filter(|&at| returns[at]).collect();
    loops.sort_by_key(|&at| signed(rank[chart.links[at].from]) - signed(rank[chart.links[at].to]));
    for at in loops {
        let link = &chart.links[at];
        items.push(Item::channel(link.stroke, order_extent + 1));
        order_extent += 2;
        let channel = items.len() - 1;
        segments.push(Segment {
            route: Route::Out,
            gap: signed(rank[link.from]),
            from: link.from,
            to: channel,
            stroke: link.stroke,
            label: String::new(),
            head: false,
            track: None,
        });
        segments.push(Segment {
            route: Route::In,
            gap: signed(rank[link.to]) - 1,
            from: channel,
            to: link.to,
            stroke: link.stroke,
            label: link.label.clone(),
            head: link.head,
            track: None,
        });
    }
    if vertical && order_extent > signed(budget) {
        return Err(Refusal::TooWide);
    }
    let last = signed(ranked.len()) - 1;
    let stride = if vertical { 1 } else { 2 };
    let mut gaps = BTreeMap::new();
    let mut extent = 0;
    for gap in -1..=last {
        let members: &[usize] = match usize::try_from(gap) {
            Ok(at) => &ranked[at],
            Err(_) => &[],
        };
        let depth = match gap {
            -1 => 0,
            _ => members
                .iter()
                .map(|&item| items[item].depth)
                .max()
                .unwrap_or(0)
                .max(1),
        };
        for &item in members {
            let item = &mut items[item];
            if matches!(item.kind, Kind::Crossing(_)) {
                item.depth = depth;
            }
            item.start = extent + (depth - item.depth).div_euclid(2);
        }
        extent += depth;
        let crossing: Vec<usize> = (0..segments.len())
            .filter(|&at| segments[at].gap == gap)
            .collect();
        if crossing.is_empty() && (gap < 0 || gap == last) {
            continue;
        }
        if !vertical && extent > signed(budget) {
            return Err(Refusal::TooWide);
        }
        if crossing.len() > MAX_SEGMENTS {
            return Err(Refusal::Unfit);
        }
        let taken = tracks(&mut segments, &crossing, &items).ok_or(Refusal::Unfit)?;
        let widest = crossing
            .iter()
            .map(|&at| signed(text::width(&segments[at].label)))
            .max()
            .unwrap_or(0);
        let label_size = match (widest, vertical) {
            (0, _) => 0,
            (_, true) => 1,
            (_, false) => widest + 2,
        };
        let start = if gap < 0 { extent - 1 } else { extent };
        let label_start = start + 1 + taken * stride;
        gaps.insert(
            gap,
            Gap {
                start,
                label_start,
                label_size,
                stride,
            },
        );
        extent = match gap == last {
            true => label_start,
            false => label_start + label_size + stride,
        };
    }
    Ok(Layout {
        vertical,
        flipped: matches!(chart.direction, Direction::Up | Direction::Left),
        items,
        segments,
        gaps,
        rank_extent: extent,
        order_extent,
    })
}

/// The layout `attempt` makes at normal spacing, else at compact spacing, that fits `cells`
/// columns and at most [`canvas::MAX_CELLS`] cells (`_e`). Only a layout too wide or too large is
/// tried again; a [`Refusal::Unfit`] ends both attempts.
fn fit(
    cells: usize,
    mut attempt: impl FnMut(Spacing) -> Result<Layout, Refusal>,
) -> Option<Layout> {
    for spacing in [Spacing::Normal, Spacing::Compact] {
        match attempt(spacing) {
            Err(Refusal::Unfit) => return None,
            Err(Refusal::TooWide) => {}
            Ok(layout) => {
                let (width, height) = layout.size()?;
                let area = width.checked_mul(height);
                if width <= cells && area.is_some_and(|area| area <= canvas::MAX_CELLS) {
                    return Some(layout);
                }
            }
        }
    }
    None
}

/// The rows of a `layout` of `chart` (`Ft`): each box and crossing; each segment along the ranks
/// from the last cell of its source to its track, across to its target's centre and on to the
/// target's first cell, or the cell before it for a head, a straight one directly, a return
/// link's exit ending at its channel and its entry starting there; each label in its gap's label
/// band; each channel along the ranks between its two tracks; and last the heads, each target's
/// link back to its head taken off.
fn paint(chart: &Chart, layout: &Layout) -> Option<Vec<String>> {
    let (width, height) = layout.size()?;
    let mut grid = Canvas::new(width, height)?;
    for item in &layout.items {
        match item.kind {
            Kind::Channel(_) => {}
            Kind::Crossing(stroke) => {
                let points: Vec<Point> = (item.start..item.start + item.depth)
                    .map(|rank| layout.at(rank, item.centre))
                    .collect();
                grid.path(&points, stroke);
            }
            Kind::Box(node) => {
                let left = item.centre - item.breadth / 2;
                let first = layout.at(item.start, left);
                let last = layout.at(item.start + item.depth - 1, left + item.breadth - 1);
                let node = &chart.nodes[node];
                let area = Area {
                    x: first.x.min(last.x),
                    y: first.y.min(last.y),
                    width: first.x.abs_diff(last.x) + 1,
                    height: first.y.abs_diff(last.y) + 1,
                };
                grid.boxed(area, &node.label, node.rounded);
            }
        }
    }
    let mut heads = Vec::new();
    // Each channel's item and the turns of its exit and its entry, in the order first met.
    let mut channels: Vec<(usize, Vec<isize>)> = Vec::new();
    for segment in &layout.segments {
        let source = &layout.items[segment.from];
        let target = &layout.items[segment.to];
        let Some(gap) = layout.gaps.get(&segment.gap) else {
            continue;
        };
        let end = match segment.head {
            true => target.start - 1,
            false => target.start,
        };
        let turn = match segment.track {
            Some(track) => gap.start + 1 + track * gap.stride,
            None => end,
        };
        let mut points: Vec<Point> = Vec::new();
        if segment.route != Route::In {
            points.extend(
                (source.start + source.depth - 1..=turn).map(|rank| layout.at(rank, source.centre)),
            );
        }
        let step = (target.centre - source.centre).signum();
        let mut order = match segment.route {
            Route::In => source.centre,
            _ => source.centre + step,
        };
        while order != target.centre + step {
            points.push(layout.at(turn, order));
            order += step;
        }
        if segment.route != Route::Out {
            points.extend((turn + 1..=end).map(|rank| layout.at(rank, target.centre)));
        }
        grid.path(&points, segment.stroke);
        let channel = match segment.route {
            Route::Plain => None,
            Route::Out => Some(segment.to),
            Route::In => Some(segment.from),
        };
        if let Some(channel) = channel {
            match channels.iter_mut().find(|(item, _)| *item == channel) {
                Some((_, turns)) => turns.push(turn),
                None => channels.push((channel, vec![turn])),
            }
        }
        if segment.head {
            heads.push((
                layout.at(end, target.centre),
                layout.at(target.start, target.centre),
            ));
        }
        if segment.label.is_empty() {
            continue;
        }
        let cells = signed(text::width(&segment.label));
        if layout.vertical {
            let at = layout.at(gap.label_start, target.centre - cells / 2);
            grid.write(at, &segment.label);
        } else {
            let first = layout.at(gap.label_start, target.centre);
            let last = layout.at(gap.label_start + gap.label_size - 1, target.centre);
            let at = Point {
                x: first.x.min(last.x) + (gap.label_size - cells - 2).div_euclid(2),
                y: first.y,
            };
            grid.write(at, &format!(" {} ", segment.label));
        }
    }
    for (channel, turns) in channels {
        let item = &layout.items[channel];
        let Kind::Channel(stroke) = item.kind else {
            continue;
        };
        let (first, last) = (turns[0], turns.get(1).copied().unwrap_or(0));
        let points: Vec<Point> = (first.min(last)..=first.max(last))
            .map(|rank| layout.at(rank, item.centre))
            .collect();
        grid.path(&points, stroke);
    }
    for (at, toward) in heads {
        let glyph = match (toward.x.cmp(&at.x), toward.y > at.y) {
            (std::cmp::Ordering::Equal, true) => "▼",
            (std::cmp::Ordering::Equal, false) => "▲",
            (std::cmp::Ordering::Greater, _) => "▶",
            (std::cmp::Ordering::Less, _) => "◀",
        };
        grid.write(at, glyph);
        grid.unlink(toward, at);
    }
    Some(grid.rows())
}

/// The rows of `chart` within `cells` columns, or `None` when it cannot be drawn or does not fit
/// at either spacing (`_e`, `Ft`).
pub(super) fn drawn(chart: &Chart, cells: usize) -> Option<Vec<String>> {
    let layout = fit(cells, |spacing| layout(chart, spacing, cells))?;
    paint(chart, &layout)
}

#[cfg(test)]
mod tests;
