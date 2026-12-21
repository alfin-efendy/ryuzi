//! Mermaid flowcharts (`graph` and `flowchart`), drawn from a fence's statements
//! (research/mermaid-fences.md, section 4). Ticket 93 reads every flowchart and draws a simple
//! path: one node to a rank, each link to the next rank. Branches, joins and links across ranks
//! (ticket 94), return links and groups (ticket 95) decline until then, and their fences stay
//! source.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::canvas::{self, Area, Canvas, Point, Stroke};
use super::text;

/// The most nodes a flowchart may have (`Et`).
const MAX_NODES: usize = 200;
/// The most directed pairs a flowchart may have (`wt`).
const MAX_LINKS: usize = 400;
/// The most ranks all links may span together, a return link counted as two (`ft`).
const MAX_SPANS: usize = 1_000;

/// A node's shapes, longest opener first: the opener, the closer and whether its corners are
/// rounded (`yt`). None has a geometry of its own.
const SHAPES: [(&str, &str, bool); 8] = [
    ("((", "))", true),
    ("([", "])", true),
    ("[[", "]]", false),
    ("[(", ")]", true),
    ("{{", "}}", false),
    ("[", "]", false),
    ("(", ")", true),
    ("{", "}", false),
];

/// The way a flowchart's ranks run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Direction {
    /// Top to bottom: `TD`, `TB` or none.
    Down,
    /// Bottom to top: `BT`.
    Up,
    /// Left to right: `LR`.
    Right,
    /// Right to left: `RL`.
    Left,
}

/// A node, in the order it was first seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Node {
    pub(super) id: String,
    /// Its label's lines: its identifier until a shape gives it one.
    pub(super) label: Vec<String>,
    /// Whether its shape rounds its corners.
    pub(super) rounded: bool,
}

/// A directed pair of nodes, by their indices, in the order it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Link {
    pub(super) from: usize,
    pub(super) to: usize,
    /// Its label on one line, empty for none.
    pub(super) label: String,
    pub(super) stroke: Stroke,
    /// Whether it ends in an arrowhead.
    pub(super) head: bool,
}

/// A flowchart as its statements read (`Ie`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chart {
    pub(super) direction: Direction,
    pub(super) nodes: Vec<Node>,
    pub(super) links: Vec<Link>,
}

/// The direction a header names (`bt`): `graph` or `flowchart`, alone or with white space and
/// `TD`, `TB`, `BT`, `LR` or `RL`.
fn direction(header: &str) -> Option<Direction> {
    let rest = header
        .strip_prefix("graph")
        .or_else(|| header.strip_prefix("flowchart"))?;
    if rest.is_empty() {
        return Some(Direction::Down);
    }
    let name = rest.trim_start_matches(text::space);
    if name.len() == rest.len() {
        return None;
    }
    match name {
        "TD" | "TB" => Some(Direction::Down),
        "BT" => Some(Direction::Up),
        "LR" => Some(Direction::Right),
        "RL" => Some(Direction::Left),
        _ => None,
    }
}

/// Whether `c` may stand in an identifier (`ee`): a letter, a number or an underscore in one
/// UTF-16 unit, as the reference tests a string a unit at a time.
fn identifier(c: char) -> bool {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_]$").expect("identifier"));
    c.len_utf16() == 1 && WORD.is_match(c.encode_utf8(&mut [0; 4]))
}

/// A statement being read, at a byte of its text.
struct Cursor<'a> {
    text: &'a str,
    at: usize,
}

impl Cursor<'_> {
    /// What is left of the statement.
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// The next character.
    fn next(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Steps past spaces and tabs (`J`).
    fn blank(&mut self) {
        self.at = self.text.len() - self.rest().trim_start_matches([' ', '\t']).len();
    }

    /// Steps past a run of `c`, giving its length (`ie`).
    fn run(&mut self, c: char) -> usize {
        let count = self.rest().len() - self.rest().trim_start_matches(c).len();
        self.at += count;
        count
    }

    /// The byte where `needle` next starts, from the cursor on.
    fn find(&self, needle: &str) -> Option<usize> {
        self.rest().find(needle).map(|at| self.at + at)
    }
}

/// Whether a link may not go on with `c`: a cross, a circle or a reversed end (`Ne`).
fn excluded(c: Option<char>) -> bool {
    matches!(c, Some('x' | 'o' | '<'))
}

/// A link's label, stroke and head.
type Arrow = (String, Stroke, bool);

/// The link at the cursor (`St`): solid hyphens or thick equals signs, two before a head and three
/// without, two without a head opening an inline label to the next pair; or dotted, `-.`, an
/// inline label to the next `.-`, more dots and at least one hyphen. A label between pipes may
/// follow the head when there is no inline label. A cross, a circle or a reversed end fails.
fn arrow(cursor: &mut Cursor) -> Option<Arrow> {
    cursor.blank();
    let first = cursor.next()?;
    let dotted = first == '-' && cursor.rest()[1..].starts_with('.');
    if first != '-' && first != '=' {
        return None;
    }
    let stroke = match (dotted, first) {
        (true, _) => Stroke::Dotted,
        (false, '=') => Stroke::Thick,
        _ => Stroke::Solid,
    };
    let mut label = "";
    if dotted {
        cursor.at += 2;
        if !matches!(cursor.next(), Some('.' | '-')) {
            let end = cursor.find(".-")?;
            label = &cursor.text[cursor.at..end];
            cursor.at = end;
        }
        cursor.run('.');
        if cursor.run('-') < 1 {
            return None;
        }
    } else {
        let count = cursor.run(first);
        if excluded(cursor.next()) {
            return None;
        }
        let inline = count == 2 && cursor.next() != Some('>');
        if inline {
            let end = cursor.find(&format!("{first}{first}"))?;
            label = &cursor.text[cursor.at..end];
            cursor.at = end;
        }
        let closing = if inline { cursor.run(first) } else { count };
        let headless = cursor.next() != Some('>');
        if closing < 2 || (headless && closing < 3) {
            return None;
        }
    }
    if excluded(cursor.next()) {
        return None;
    }
    let head = cursor.next() == Some('>');
    if head {
        cursor.at += 1;
    }
    cursor.blank();
    if cursor.next() == Some('|') {
        let end = cursor.text[cursor.at + 1..].find('|')? + cursor.at + 1;
        if !text::trim(label).is_empty() {
            return None;
        }
        label = &cursor.text[cursor.at + 1..end];
        cursor.at = end + 1;
    }
    let label = text::trim(&text::label(label).join(" ")).to_owned();
    Some((label, stroke, head))
}

/// A flowchart while its statements are read.
struct Reading {
    chart: Chart,
    /// Each node's index by its identifier.
    by_id: HashMap<String, usize>,
    /// The directed pairs read.
    linked: HashSet<(usize, usize)>,
}

impl Reading {
    /// The node at the cursor (`kt`): its identifier, then an optional shape and label right after
    /// it. A new identifier is a new node; a label may replace one the node shows as its identifier
    /// or repeat the one it has, and sets the rounding; a bare reuse leaves the node alone.
    fn node(&mut self, cursor: &mut Cursor) -> Option<usize> {
        cursor.blank();
        let start = cursor.at;
        while cursor.next().is_some_and(identifier) {
            cursor.at += cursor.next().map_or(0, char::len_utf8);
        }
        let id = &cursor.text[start..cursor.at];
        if id.is_empty() {
            return None;
        }
        let shape = SHAPES
            .iter()
            .find(|(opener, ..)| cursor.rest().starts_with(opener));
        let mut label = None;
        if let Some((opener, closer, _)) = shape {
            let body = cursor.at + opener.len();
            let quoted = cursor.text[body..].starts_with('"');
            let quote = match quoted {
                true => Some(cursor.text[body + 1..].find('"')? + body + 1),
                false => None,
            };
            let from = quote.unwrap_or(body);
            let end = cursor.text[from..].find(closer)? + from;
            let raw = &cursor.text[body..end];
            if raw.starts_with(['/', '\\']) {
                return None;
            }
            if let Some(quote) = quote {
                if !text::trim(&cursor.text[quote + 1..end]).is_empty() {
                    return None;
                }
            }
            label = Some(text::label(raw));
            cursor.at = end + closer.len();
        }
        if cursor.rest().starts_with(":::") {
            return None;
        }
        let rounded = shape.is_some_and(|(.., rounded)| *rounded);
        match (self.by_id.get(id), label) {
            (Some(&index), Some(label)) => {
                let node = &mut self.chart.nodes[index];
                let shown = node.label.join("\n");
                if shown != label.join("\n") && shown != id {
                    return None;
                }
                node.label = label;
                node.rounded = rounded;
                Some(index)
            }
            (Some(&index), None) => Some(index),
            (None, label) => {
                if self.chart.nodes.len() >= MAX_NODES {
                    return None;
                }
                let index = self.chart.nodes.len();
                self.by_id.insert(id.to_owned(), index);
                self.chart.nodes.push(Node {
                    id: id.to_owned(),
                    label: label.unwrap_or_else(|| vec![id.to_owned()]),
                    rounded,
                });
                Some(index)
            }
        }
    }

    /// The set of nodes at the cursor, joined by `&` (`Le`); a node twice fails it.
    fn set(&mut self, cursor: &mut Cursor) -> Option<Vec<usize>> {
        let mut set = Vec::new();
        loop {
            let node = self.node(cursor)?;
            if set.contains(&node) {
                return None;
            }
            set.push(node);
            cursor.blank();
            if cursor.next() != Some('&') {
                return Some(set);
            }
            cursor.at += 1;
        }
    }

    /// A statement of sets chained by links (`Mt`): every node of a set to every node of the next,
    /// left-major. The statement fails on anything left over, a pair read before or a link past
    /// [`MAX_LINKS`].
    fn statement(&mut self, text: &str) -> Option<()> {
        let mut cursor = Cursor { text, at: 0 };
        let mut from = self.set(&mut cursor)?;
        loop {
            cursor.blank();
            if cursor.at >= text.len() {
                return Some(());
            }
            let (label, stroke, head) = arrow(&mut cursor)?;
            let to = self.set(&mut cursor)?;
            if self.chart.links.len() + from.len() * to.len() > MAX_LINKS {
                return None;
            }
            for &source in &from {
                for &target in &to {
                    if !self.linked.insert((source, target)) {
                        return None;
                    }
                    self.chart.links.push(Link {
                        from: source,
                        to: target,
                        label: label.clone(),
                        stroke,
                        head,
                    });
                }
            }
            from = to;
        }
    }
}

/// The flowchart `statements` read, or `None` when they do not (`Ie`): a header, then statements
/// of nodes and links, at least one node, and the identifiers the labels hide within
/// [`text::HIDDEN_BUDGET`]. A group (`subgraph` to `end`) is ticket 95's and fails until then;
/// an `end` with no group open fails.
pub(super) fn chart(statements: &[String]) -> Option<Chart> {
    let direction = direction(statements.first()?)?;
    let mut reading = Reading {
        chart: Chart {
            direction,
            nodes: Vec::new(),
            links: Vec::new(),
        },
        by_id: HashMap::new(),
        linked: HashSet::new(),
    };
    for statement in &statements[1..] {
        if statement == "end" || statement.starts_with("subgraph ") {
            return None;
        }
        reading.statement(statement)?;
    }
    let chart = reading.chart;
    let mut hidden = text::Hidden::default();
    let spent = chart
        .nodes
        .iter()
        .all(|node| hidden.spend(&node.id, &node.label));
    (!chart.nodes.is_empty() && spent).then_some(chart)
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

/// A node placed on its rank.
struct Placed {
    /// The index of its node.
    node: usize,
    /// Its centre across the ranks.
    centre: isize,
    /// Its size across the ranks.
    breadth: isize,
    /// Its size along the ranks.
    depth: isize,
    /// Its first cell along the ranks.
    start: isize,
}

/// The room between a rank and the next.
struct Gap {
    /// Where its link's label goes along the ranks.
    label_start: isize,
    /// The cells the label takes along the ranks.
    label_size: isize,
}

/// A simple path laid out (`Re`): its nodes in rank order, the link and the gap after each rank
/// but the last, and its size along and across the ranks.
struct Layout {
    vertical: bool,
    flipped: bool,
    placed: Vec<Placed>,
    /// The index of the link from each node of the path to the next.
    steps: Vec<usize>,
    gaps: Vec<Gap>,
    rank_extent: isize,
    order_extent: isize,
}

impl Layout {
    /// The cell at `rank` along the ranks and `order` across them (`O`): the ranks reflected for
    /// `BT` and `RL`, down the rows when vertical and along the columns otherwise.
    fn at(&self, rank: isize, order: isize) -> Point {
        let rank = match self.flipped {
            true => self.rank_extent - 1 - rank,
            false => rank,
        };
        match self.vertical {
            true => Point { x: order, y: rank },
            false => Point { x: rank, y: order },
        }
    }
}

/// `cells` as a coordinate.
fn signed(cells: usize) -> isize {
    isize::try_from(cells).unwrap_or(isize::MAX)
}

/// The layout of `chart` within `budget` columns (`Re`, section 4, steps 1, 2, 7 and 8), when it
/// is a simple path: every rank one node and every link to the next rank. A labelled link into a
/// node with more than one link in, more than [`MAX_SPANS`] ranks spanned, or a path too wide
/// declines. Links that return, cross a rank or share one with another node are tickets 94's and
/// 95's and decline until then. With one node to a rank compact spacing changes nothing, so the
/// compact retry of `_e` would decline too.
fn layout(chart: &Chart, budget: usize) -> Option<Layout> {
    let vertical = matches!(chart.direction, Direction::Down | Direction::Up);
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
    let forward: Vec<(usize, usize)> = chart
        .links
        .iter()
        .zip(&returns)
        .filter(|(_, &returning)| !returning)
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
        return None;
    }
    let spans: usize = chart
        .links
        .iter()
        .zip(&returns)
        .map(|(link, &returning)| match returning {
            true => 2,
            false => rank[link.to] - rank[link.from],
        })
        .sum();
    if spans > MAX_SPANS {
        return None;
    }
    // A simple path: no return, one node to a rank and every link to the next rank.
    if returns.contains(&true) {
        return None;
    }
    let mut path = vec![None; count];
    for node in 0..count {
        if path[rank[node]].replace(node).is_some() {
            return None;
        }
    }
    let path: Vec<usize> = path.into_iter().map_while(|node| node).collect();
    let steps = path
        .windows(2)
        .map(|pair| {
            chart
                .links
                .iter()
                .position(|link| link.from == pair[0] && link.to == pair[1])
        })
        .collect::<Option<Vec<usize>>>()?;
    if steps.len() != chart.links.len() {
        return None;
    }
    let mut placed: Vec<Placed> = path
        .into_iter()
        .map(|node| {
            let (width, height) = canvas::box_size(&chart.nodes[node].label);
            let (breadth, depth) = match vertical {
                true => (width, height),
                false => (height, width),
            };
            Placed {
                node,
                centre: 0,
                breadth: signed(breadth),
                depth: signed(depth),
                start: 0,
            }
        })
        .collect();
    // The slot a node takes across the ranks: a vertical one's widened for its link's label.
    let slots: Vec<isize> = placed
        .iter()
        .map(|place| match labels[place.node] {
            label if vertical && !label.is_empty() => {
                place.breadth.max(signed(text::width(label)) + 2)
            }
            _ => place.breadth,
        })
        .collect();
    // Every node of a path takes the first one's centre (`gt`), then the path is moved to start at
    // zero.
    let centre = slots[0] / 2;
    let shift = slots
        .iter()
        .map(|slot| centre - slot / 2)
        .min()
        .unwrap_or(0);
    let order_extent = slots
        .iter()
        .map(|slot| centre - shift - slot / 2 + slot)
        .max()
        .unwrap_or(0);
    if vertical && order_extent > signed(budget) {
        return None;
    }
    let mut gaps = Vec::new();
    let mut extent = 0;
    let last = placed.len() - 1;
    for (index, place) in placed.iter_mut().enumerate() {
        place.centre = centre - shift;
        place.start = extent;
        extent += place.depth;
        if index == last {
            break;
        }
        if !vertical && extent > signed(budget) {
            return None;
        }
        // The link into the next rank is straight: it takes no track.
        let width = signed(text::width(&chart.links[steps[index]].label));
        let stride = if vertical { 1 } else { 2 };
        let label_size = match (width, vertical) {
            (0, _) => 0,
            (_, true) => 1,
            (_, false) => width + 2,
        };
        let label_start = extent + 1;
        gaps.push(Gap {
            label_start,
            label_size,
        });
        extent = label_start + label_size + stride;
    }
    Some(Layout {
        vertical,
        flipped: matches!(chart.direction, Direction::Up | Direction::Left),
        placed,
        steps,
        gaps,
        rank_extent: extent,
        order_extent,
    })
}

/// The rows of a simple path's `layout` (`Ft`): each box, each link straight from the last cell of
/// its source to its target's first cell, or to the cell before it for a head, its label over the
/// link, and last the heads, each target's link back to its head taken off.
fn paint(chart: &Chart, layout: &Layout, width: usize, height: usize) -> Option<Vec<String>> {
    let mut grid = Canvas::new(width, height)?;
    for place in &layout.placed {
        let left = place.centre - place.breadth / 2;
        let first = layout.at(place.start, left);
        let last = layout.at(place.start + place.depth - 1, left + place.breadth - 1);
        let node = &chart.nodes[place.node];
        let area = Area {
            x: first.x.min(last.x),
            y: first.y.min(last.y),
            width: first.x.abs_diff(last.x) + 1,
            height: first.y.abs_diff(last.y) + 1,
        };
        grid.boxed(area, &node.label, node.rounded);
    }
    let mut heads = Vec::new();
    for ((pair, gap), &step) in layout
        .placed
        .windows(2)
        .zip(&layout.gaps)
        .zip(&layout.steps)
    {
        let (source, target) = (&pair[0], &pair[1]);
        let link = &chart.links[step];
        let end = match link.head {
            true => target.start - 1,
            false => target.start,
        };
        let points: Vec<Point> = (source.start + source.depth - 1..=end)
            .map(|rank| layout.at(rank, source.centre))
            .collect();
        grid.path(&points, link.stroke);
        if link.head {
            heads.push((
                layout.at(end, target.centre),
                layout.at(target.start, target.centre),
            ));
        }
        if link.label.is_empty() {
            continue;
        }
        let cells = signed(text::width(&link.label));
        if layout.vertical {
            let at = layout.at(gap.label_start, target.centre - cells / 2);
            grid.write(at, &link.label);
        } else {
            let first = layout.at(gap.label_start, target.centre);
            let last = layout.at(gap.label_start + gap.label_size - 1, target.centre);
            let at = Point {
                x: first.x.min(last.x) + (gap.label_size - cells - 2).div_euclid(2),
                y: first.y,
            };
            grid.write(at, &format!(" {} ", link.label));
        }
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

/// The rows of the flowchart `statements` make within `cells` columns, or `None` when they make
/// none or it does not fit (`Ie` and `_e`): wider than `cells` or above [`canvas::MAX_CELLS`]
/// cells.
pub(super) fn diagram(statements: &[String], cells: usize) -> Option<Vec<String>> {
    let chart = chart(statements)?;
    let layout = layout(&chart, cells)?;
    let along = usize::try_from(layout.rank_extent).ok()?;
    let across = usize::try_from(layout.order_extent).ok()?;
    let (width, height) = match layout.vertical {
        true => (across, along),
        false => (along, across),
    };
    if width > cells || width.checked_mul(height)? > canvas::MAX_CELLS {
        return None;
    }
    paint(&chart, &layout, width, height)
}

#[cfg(test)]
mod tests;
