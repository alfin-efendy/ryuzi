//! Mermaid flowcharts (`graph` and `flowchart`), drawn from a fence's statements
//! (research/mermaid-fences.md, section 4). Ticket 93 reads every flowchart; ticket 94 places
//! and draws its forward graph ([`layout`]): branches, joins, side-by-side nodes and links across
//! ranks; ticket 95 routes its return links through channels beside the ranks and reads its
//! groups (`subgraph` to `end`), each summed up on a row of its own below the drawing.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::canvas::Stroke;
use super::text;

/// The most nodes a flowchart may have (`Et`).
const MAX_NODES: usize = 200;
/// The most directed pairs a flowchart may have (`wt`).
const MAX_LINKS: usize = 400;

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

/// A group of nodes, `subgraph` to `end`, in the order declared (`At`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Group {
    /// Its title, its label's lines joined by spaces.
    pub(super) title: String,
    /// Its nodes by index, in the order each first stood in it.
    pub(super) members: Vec<usize>,
}

/// A flowchart as its statements read (`Ie`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chart {
    pub(super) direction: Direction,
    pub(super) nodes: Vec<Node>,
    pub(super) links: Vec<Link>,
    pub(super) groups: Vec<Group>,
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

/// Whether `c` is a letter, a number or an underscore (`ee`).
fn word(c: char) -> bool {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_]$").expect("identifier"));
    WORD.is_match(c.encode_utf8(&mut [0; 4]))
}

/// Whether `c` may stand in a node's identifier (`ee`): a [`word`] character in one UTF-16 unit,
/// as the reference tests a node's identifier a unit at a time.
fn identifier(c: char) -> bool {
    c.len_utf16() == 1 && word(c)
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
    /// The group open, by index: groups do not nest.
    open: Option<usize>,
    /// Each grouped node's group, by their indices.
    group_of: HashMap<usize, usize>,
    /// Each group's name: its identifier, or its title when it has none.
    names: HashSet<String>,
    /// The cells the groups' names hide.
    hidden: text::Hidden,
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
        let index = match (self.by_id.get(id), label) {
            (Some(&index), Some(label)) => {
                let node = &mut self.chart.nodes[index];
                let shown = node.label.join("\n");
                if shown != label.join("\n") && shown != id {
                    return None;
                }
                node.label = label;
                node.rounded = rounded;
                index
            }
            (Some(&index), None) => index,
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
                index
            }
        };
        self.join(index)?;
        Some(index)
    }

    /// Makes node `index` a member of the open group the first time it is used in one; a node
    /// already in another group fails (`kt`).
    fn join(&mut self, index: usize) -> Option<()> {
        let Some(open) = self.open else {
            return Some(());
        };
        match self.group_of.get(&index) {
            Some(&group) => (group == open).then_some(()),
            None => {
                self.group_of.insert(index, open);
                self.chart.groups[open].members.push(index);
                Some(())
            }
        }
    }

    /// Opens the group of `subgraph <rest>` (`At`): a plain title, or a name of letters, numbers
    /// and underscores before a bracketed title. Its name spends the hidden cells its title hides
    /// (`Y`). A group inside another fails.
    fn subgraph(&mut self, rest: &str) -> Option<()> {
        let rest = text::trim(rest);
        let bracket = rest.find('[').filter(|&at| at > 0 && rest.ends_with(']'));
        let (id, title) = match bracket {
            Some(at) => (text::trim(&rest[..at]), &rest[at + 1..rest.len() - 1]),
            None => ("", rest),
        };
        if rest.is_empty() || !id.chars().all(word) || self.open.is_some() {
            return None;
        }
        let lines = text::label(title);
        if !self.hidden.spend(id, &lines) {
            return None;
        }
        let title = lines.join(" ");
        self.names.insert(match bracket {
            Some(_) => id.to_owned(),
            None => title.clone(),
        });
        self.open = Some(self.chart.groups.len());
        self.chart.groups.push(Group {
            title,
            members: Vec::new(),
        });
        Some(())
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
/// of nodes and links and groups (`subgraph` to an exact `end`), at least one node, and the
/// identifiers the labels and group names hide within [`text::HIDDEN_BUDGET`]. A group left open,
/// an `end` with none open and a node whose identifier names a group fail.
pub(super) fn chart(statements: &[String]) -> Option<Chart> {
    let direction = direction(statements.first()?)?;
    let mut reading = Reading {
        chart: Chart {
            direction,
            nodes: Vec::new(),
            links: Vec::new(),
            groups: Vec::new(),
        },
        by_id: HashMap::new(),
        linked: HashSet::new(),
        open: None,
        group_of: HashMap::new(),
        names: HashSet::new(),
        hidden: text::Hidden::default(),
    };
    for statement in &statements[1..] {
        if statement == "end" {
            reading.open.take()?;
            continue;
        }
        match statement.strip_prefix("subgraph ") {
            Some(rest) => reading.subgraph(rest)?,
            None => reading.statement(statement)?,
        }
    }
    let Reading {
        chart,
        open,
        names,
        mut hidden,
        ..
    } = reading;
    let named = chart.nodes.iter().any(|node| names.contains(&node.id));
    let spent = chart
        .nodes
        .iter()
        .all(|node| hidden.spend(&node.id, &node.label));
    (open.is_none() && !chart.nodes.is_empty() && !named && spent).then_some(chart)
}

/// The rows of the flowchart `statements` make within `cells` columns, or `None` when they make
/// none or it does not fit at either spacing (`Ie` and `_e`): wider than `cells` or above
/// 400,000 cells, or with a group's summary wider than `cells`. The summaries follow the
/// drawing's rows and count in its height.
pub(super) fn diagram(statements: &[String], cells: usize) -> Option<Vec<String>> {
    let chart = chart(statements)?;
    let summaries = summaries(&chart);
    if summaries.iter().any(|row| text::width(row) > cells) {
        return None;
    }
    let mut rows = layout::drawn(&chart, cells)?;
    rows.extend(summaries);
    Some(rows)
}

/// The summary row of each group of `chart`, in the order declared (`_e`): `subgraph`, its title,
/// a colon and its members' final labels, each on one line, in the order they joined it, with
/// nothing drawn around them. An empty group keeps the space after its colon.
fn summaries(chart: &Chart) -> Vec<String> {
    chart
        .groups
        .iter()
        .map(|group| {
            let members: Vec<String> = group
                .members
                .iter()
                .map(|&node| chart.nodes[node].label.join(" "))
                .collect();
            format!("subgraph {}: {}", group.title, members.join(", "))
        })
        .collect()
}

mod layout;

#[cfg(test)]
mod tests;
