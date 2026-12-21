//! The grid a Mermaid drawing is painted on, shared by the flowchart and the sequence diagram
//! (research/mermaid-fences.md, section 3, "Shared canvas": `oe`, `H`, `U`, `Ce`, `re`, `C`, `z`
//! and `ne`). A cell holds the directions its lines leave in, the strongest stroke among them,
//! whether a corner is rounded and, over all of that, text.

use super::text;

/// The most cells a drawing's grid may hold, checked before it is made (`ne`).
pub(super) const MAX_CELLS: usize = 400_000;

/// A cell's line toward the row above.
const UP: u8 = 1;
/// A cell's line toward the row below.
const DOWN: u8 = 2;
/// A cell's line toward the column to its left.
const LEFT: u8 = 4;
/// A cell's line toward the column to its right.
const RIGHT: u8 = 8;

/// How a line is stroked; a stronger stroke wins where lines meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stroke {
    Solid,
    Dotted,
    Thick,
}

/// A cell's place: its column and row, either of which may lie outside the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Point {
    pub(super) x: isize,
    pub(super) y: isize,
}

/// A rectangle of cells: its top left cell and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Area {
    pub(super) x: isize,
    pub(super) y: isize,
    pub(super) width: usize,
    pub(super) height: usize,
}

/// The cells of a box around `lines` with one space either side of the widest (`z`'s usual
/// size): the widest line's cells plus four, by the line count plus two.
pub(super) fn box_size(lines: &[String]) -> (usize, usize) {
    let widest = lines
        .iter()
        .map(|line| text::width(line))
        .max()
        .unwrap_or(0);
    (widest + 4, lines.len() + 2)
}

/// The direction from `from` to its neighbour `to`: right or left when the column changes, else
/// down or up.
fn direction(from: Point, to: Point) -> u8 {
    if to.x > from.x {
        RIGHT
    } else if to.x < from.x {
        LEFT
    } else if to.y > from.y {
        DOWN
    } else {
        UP
    }
}

/// The direction back from where `direction` leads.
fn opposite(direction: u8) -> u8 {
    match direction {
        RIGHT => LEFT,
        LEFT => RIGHT,
        DOWN => UP,
        _ => DOWN,
    }
}

/// A drawing's grid.
#[derive(Debug)]
pub(super) struct Canvas {
    width: usize,
    height: usize,
    /// Each cell's directions, as [`UP`], [`DOWN`], [`LEFT`] and [`RIGHT`] together.
    links: Vec<u8>,
    /// Each cell's strongest stroke.
    strokes: Vec<Stroke>,
    /// Whether each cell is a rounded corner.
    rounded: Vec<bool>,
    /// Each cell's text, empty for the further cells of a wide cluster.
    glyphs: Vec<Option<String>>,
}

impl Canvas {
    /// An empty grid `width` cells by `height`, or `None` when it would hold more than
    /// [`MAX_CELLS`] cells or its size overflows; nothing is allocated then.
    pub(super) fn new(width: usize, height: usize) -> Option<Canvas> {
        let cells = width
            .checked_mul(height)
            .filter(|&cells| cells <= MAX_CELLS)?;
        Some(Canvas {
            width,
            height,
            links: vec![0; cells],
            strokes: vec![Stroke::Solid; cells],
            rounded: vec![false; cells],
            glyphs: vec![None; cells],
        })
    }

    /// The index of the cell at `at`, when it lies in the grid.
    fn index(&self, at: Point) -> Option<usize> {
        let x = usize::try_from(at.x).ok().filter(|&x| x < self.width)?;
        let y = usize::try_from(at.y).ok().filter(|&y| y < self.height)?;
        Some(y * self.width + x)
    }

    /// Joins the neighbouring cells `from` and `to` with a line stroked `stroke`, when both lie in
    /// the grid one step apart (`H`).
    pub(super) fn link(&mut self, from: Point, to: Point, stroke: Stroke) {
        let (Some(start), Some(end)) = (self.index(from), self.index(to)) else {
            return;
        };
        if from.x.abs_diff(to.x) + from.y.abs_diff(to.y) != 1 {
            return;
        }
        let toward = direction(from, to);
        for (cell, direction) in [(start, toward), (end, opposite(toward))] {
            self.links[cell] |= direction;
            self.strokes[cell] = self.strokes[cell].max(stroke);
        }
    }

    /// Takes the line from `from` toward its neighbour `toward` off `from` alone (`Ce`).
    pub(super) fn unlink(&mut self, from: Point, toward: Point) {
        if let Some(cell) = self.index(from) {
            self.links[cell] &= !direction(from, toward);
        }
    }

    /// Joins each point of `points` to the next (`U`).
    pub(super) fn path(&mut self, points: &[Point], stroke: Stroke) {
        for pair in points.windows(2) {
            self.link(pair[0], pair[1], stroke);
        }
    }

    /// Writes `text` from `at`, a cluster at a time, each only when all its cells lie in the grid;
    /// a wide cluster's further cells are empty, and a cluster of no cells after the first joins
    /// the cell before it (`C`).
    pub(super) fn write(&mut self, at: Point, text: &str) {
        let Some(row) = usize::try_from(at.y).ok().filter(|&y| y < self.height) else {
            return;
        };
        let start = row * self.width;
        let mut x = at.x;
        for (cluster, cells) in text::clusters(text) {
            let column = usize::try_from(x)
                .ok()
                .filter(|&column| column + cells <= self.width);
            match column {
                Some(column) if cells > 0 => {
                    self.glyphs[start + column] = Some(cluster.to_owned());
                    for further in 1..cells {
                        self.glyphs[start + column + further] = Some(String::new());
                    }
                }
                // The cell before the first column is the end of the row above, as traced.
                Some(column) if x > at.x => {
                    if let Some(before) = (start + column).checked_sub(1) {
                        self.glyphs[before]
                            .get_or_insert_with(String::new)
                            .push_str(cluster);
                    }
                }
                _ => {}
            }
            x = x.saturating_add_unsigned(cells);
        }
    }

    /// A box over `area`: its edges linked, its inside cleared to spaces, its corners rounded when
    /// `rounded`, and `lines` centred in it, each line on its own, the offsets floored (`z`).
    /// Cells of the box outside the grid are left alone.
    pub(super) fn boxed(&mut self, area: Area, lines: &[String], rounded: bool) {
        let at = |x: isize, y: isize| Point { x, y };
        let (Ok(width), Ok(height)) = (isize::try_from(area.width), isize::try_from(area.height))
        else {
            return;
        };
        let (right, bottom) = (area.x + width - 1, area.y + height - 1);
        for x in area.x..right {
            self.link(at(x, area.y), at(x + 1, area.y), Stroke::Solid);
            self.link(at(x, bottom), at(x + 1, bottom), Stroke::Solid);
        }
        for y in area.y..bottom {
            self.link(at(area.x, y), at(area.x, y + 1), Stroke::Solid);
            self.link(at(right, y), at(right, y + 1), Stroke::Solid);
        }
        for y in area.y + 1..bottom {
            for x in area.x + 1..right {
                if let Some(cell) = self.index(at(x, y)) {
                    self.glyphs[cell] = Some(" ".to_owned());
                }
            }
        }
        if rounded {
            for corner in [
                at(area.x, area.y),
                at(right, area.y),
                at(area.x, bottom),
                at(right, bottom),
            ] {
                if let Some(cell) = self.index(corner) {
                    self.rounded[cell] = true;
                }
            }
        }
        let count = isize::try_from(lines.len()).unwrap_or(isize::MAX);
        let top = area.y + (height - count).div_euclid(2);
        for (y, line) in (top..).zip(lines) {
            let cells = isize::try_from(text::width(line)).unwrap_or(isize::MAX);
            self.write(at(area.x + (width - cells).div_euclid(2), y), line);
        }
    }

    /// The grid's rows: each cell's text, else its line, the end of each row trimmed as
    /// JavaScript trims it (`re`). Only a straight cell takes its stroke; a rounded corner shows
    /// its arc.
    pub(super) fn rows(&self) -> Vec<String> {
        const GLYPHS: [&str; 16] = [
            " ", "│", "│", "│", "─", "┘", "┐", "┤", "─", "└", "┌", "├", "─", "┴", "┬", "┼",
        ];
        (0..self.height)
            .map(|y| {
                let mut row = String::new();
                for cell in y * self.width..(y + 1) * self.width {
                    if let Some(glyph) = &self.glyphs[cell] {
                        row.push_str(glyph);
                        continue;
                    }
                    let links = self.links[cell];
                    let rounded = self.rounded[cell];
                    row.push_str(match (links, self.strokes[cell]) {
                        (3, Stroke::Solid) => "│",
                        (3, Stroke::Dotted) => "┆",
                        (3, Stroke::Thick) => "┃",
                        (12, Stroke::Solid) => "─",
                        (12, Stroke::Dotted) => "┄",
                        (12, Stroke::Thick) => "━",
                        (5, _) if rounded => "╯",
                        (6, _) if rounded => "╮",
                        (9, _) if rounded => "╰",
                        (10, _) if rounded => "╭",
                        (links, _) => GLYPHS[usize::from(links & 15)],
                    });
                }
                text::trim_end(&row).to_owned()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: isize, y: isize) -> Point {
        Point { x, y }
    }

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    /// Each of the sixteen masks at the middle of a 3x3 grid, its neighbours joined to it.
    #[test]
    fn every_link_mask_has_its_glyph() {
        let glyphs: Vec<char> = " │││─┘┐┤─└┌├─┴┬┼".chars().collect();
        for (mask, glyph) in glyphs.into_iter().enumerate() {
            let mut canvas = Canvas::new(3, 3).unwrap();
            let middle = at(1, 1);
            let joined = |direction: usize| mask & direction != 0;
            if joined(1) {
                canvas.link(middle, at(1, 0), Stroke::Solid);
            }
            if joined(2) {
                canvas.link(middle, at(1, 2), Stroke::Solid);
            }
            if joined(4) {
                canvas.link(middle, at(0, 1), Stroke::Solid);
            }
            if joined(8) {
                canvas.link(middle, at(2, 1), Stroke::Solid);
            }
            let row = |text: String| text.trim_end().to_owned();
            assert_eq!(
                canvas.rows(),
                [
                    row(format!(" {}", if joined(1) { "│" } else { "" })),
                    row(format!(
                        "{}{glyph}{}",
                        if joined(4) { "─" } else { " " },
                        if joined(8) { "─" } else { "" }
                    )),
                    row(format!(" {}", if joined(2) { "│" } else { "" })),
                ],
                "mask {mask}"
            );
        }
    }

    #[test]
    fn only_straight_cells_take_the_strongest_stroke() {
        let mut canvas = Canvas::new(1, 3).unwrap();
        canvas.link(at(0, 0), at(0, 1), Stroke::Thick);
        canvas.link(at(0, 1), at(0, 2), Stroke::Dotted);
        // The ends have one direction each and stay solid.
        assert_eq!(canvas.rows(), ["│", "┃", "│"]);
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.path(&[at(0, 0), at(1, 0), at(2, 0)], Stroke::Dotted);
        canvas.link(at(1, 0), at(2, 0), Stroke::Solid);
        assert_eq!(canvas.rows(), ["─┄─"]);
        let mut canvas = Canvas::new(1, 3).unwrap();
        canvas.path(&[at(0, 0), at(0, 1), at(0, 2)], Stroke::Dotted);
        assert_eq!(canvas.rows(), ["│", "┆", "│"]);
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.path(&[at(0, 0), at(1, 0), at(2, 0)], Stroke::Thick);
        assert_eq!(canvas.rows(), ["─━─"]);
        // A corner never takes a stroke.
        let mut canvas = Canvas::new(2, 2).unwrap();
        canvas.path(&[at(0, 0), at(1, 0), at(1, 1)], Stroke::Thick);
        assert_eq!(canvas.rows(), ["─┐", " │"]);
    }

    #[test]
    fn links_join_only_neighbours_inside_the_grid() {
        let mut canvas = Canvas::new(3, 2).unwrap();
        canvas.link(at(0, 0), at(2, 0), Stroke::Solid);
        canvas.link(at(0, 0), at(1, 1), Stroke::Solid);
        canvas.link(at(-1, 0), at(0, 0), Stroke::Solid);
        canvas.link(at(2, 1), at(3, 1), Stroke::Solid);
        canvas.link(at(0, 1), at(0, 2), Stroke::Solid);
        assert_eq!(canvas.rows(), ["", ""]);
    }

    #[test]
    fn unlinking_clears_one_direction_of_one_cell() {
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.path(&[at(0, 0), at(1, 0), at(2, 0)], Stroke::Solid);
        canvas.unlink(at(2, 0), at(1, 0));
        assert_eq!(canvas.rows(), ["──"]);
        canvas.unlink(at(1, 0), at(0, 0));
        // The middle keeps its line to the right.
        assert_eq!(canvas.rows(), ["──"]);
        canvas.unlink(at(1, 0), at(2, 0));
        assert_eq!(canvas.rows(), ["─"]);
        canvas.unlink(at(5, 0), at(4, 0));
        assert_eq!(canvas.rows(), ["─"]);
    }

    #[test]
    fn a_box_is_linked_cleared_and_optionally_rounded() {
        let mut canvas = Canvas::new(5, 3).unwrap();
        canvas.boxed(
            Area {
                x: 0,
                y: 0,
                width: 5,
                height: 3,
            },
            &lines(&["A"]),
            false,
        );
        assert_eq!(canvas.rows(), ["┌───┐", "│ A │", "└───┘"]);
        let mut canvas = Canvas::new(6, 3).unwrap();
        canvas.boxed(
            Area {
                x: 1,
                y: 0,
                width: 5,
                height: 3,
            },
            &lines(&["B"]),
            true,
        );
        assert_eq!(canvas.rows(), [" ╭───╮", " │ B │", " ╰───╯"]);
        // A rounded corner a line joins is a tee, not rounded.
        let mut canvas = Canvas::new(4, 4).unwrap();
        canvas.boxed(
            Area {
                x: 0,
                y: 1,
                width: 4,
                height: 3,
            },
            &[],
            true,
        );
        canvas.link(at(0, 0), at(0, 1), Stroke::Solid);
        assert_eq!(canvas.rows(), ["│", "├──╮", "│  │", "╰──╯"]);
    }

    #[test]
    fn box_lines_are_centred_with_floored_offsets() {
        let mut canvas = Canvas::new(9, 5).unwrap();
        canvas.boxed(
            Area {
                x: 0,
                y: 0,
                width: 9,
                height: 5,
            },
            &lines(&["ab", "abcd"]),
            false,
        );
        assert_eq!(
            canvas.rows(),
            [
                "┌───────┐",
                "│  ab   │",
                "│ abcd  │",
                "│       │",
                "└───────┘"
            ]
        );
        // A line wider than its box starts left of it: only its clusters inside are written.
        let mut canvas = Canvas::new(4, 3).unwrap();
        canvas.boxed(
            Area {
                x: 0,
                y: 0,
                width: 4,
                height: 3,
            },
            &lines(&["abcdef"]),
            false,
        );
        assert_eq!(canvas.rows(), ["┌──┐", "bcde", "└──┘"]);
    }

    #[test]
    fn a_box_fits_its_widest_label_with_a_space_each_side() {
        assert_eq!(box_size(&lines(&["A"])), (5, 3));
        assert_eq!(box_size(&lines(&["ab", "中中中"])), (10, 4));
        assert_eq!(box_size(&lines(&[""])), (4, 3));
    }

    #[test]
    fn text_wins_over_lines_and_writes_whole_clusters_only() {
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.path(&[at(0, 0), at(1, 0), at(2, 0)], Stroke::Solid);
        canvas.write(at(1, 0), "x");
        assert_eq!(canvas.rows(), ["─x─"]);
        // A wide cluster's second cell is empty and hides the line under it.
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.path(&[at(0, 0), at(1, 0), at(2, 0)], Stroke::Solid);
        canvas.write(at(0, 0), "中");
        assert_eq!(canvas.rows(), ["中─"]);
        // A cluster that would cross the edge is left out, the ones after it too.
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.write(at(1, 0), "中a");
        canvas.write(at(2, 0), "中");
        assert_eq!(canvas.rows(), [" 中"]);
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.write(at(2, 0), "中b");
        assert_eq!(canvas.rows(), [""]);
        let mut canvas = Canvas::new(3, 1).unwrap();
        canvas.write(at(-1, 0), "abcd");
        canvas.write(at(0, 1), "z");
        canvas.write(at(0, -1), "z");
        assert_eq!(canvas.rows(), ["bcd"]);
    }

    #[test]
    fn a_cluster_of_no_cells_joins_the_cell_before_it() {
        let mut canvas = Canvas::new(4, 1).unwrap();
        canvas.write(at(0, 0), "a\u{200b}b");
        assert_eq!(canvas.rows(), ["a\u{200b}b"]);
        // At the start there is no cell before it.
        let mut canvas = Canvas::new(4, 1).unwrap();
        canvas.write(at(1, 0), "\u{200b}a");
        assert_eq!(canvas.rows(), [" a"]);
        // A combining mark stays in its cluster.
        let mut canvas = Canvas::new(4, 1).unwrap();
        canvas.write(at(0, 0), "e\u{301}x");
        assert_eq!(canvas.rows(), ["e\u{301}x"]);
    }

    #[test]
    fn rows_are_trimmed_as_javascript_trims_them() {
        let mut canvas = Canvas::new(6, 2).unwrap();
        canvas.write(at(0, 0), "a\u{a0} ");
        canvas.write(at(0, 1), "b\u{feff}");
        assert_eq!(canvas.rows(), ["a", "b"]);
        let mut canvas = Canvas::new(8, 3).unwrap();
        canvas.boxed(
            Area {
                x: 0,
                y: 0,
                width: 3,
                height: 3,
            },
            &[],
            false,
        );
        assert_eq!(canvas.rows(), ["┌─┐", "│ │", "└─┘"]);
    }

    #[test]
    fn a_grid_above_400000_cells_or_overflowing_is_refused() {
        assert!(Canvas::new(400_000, 1).is_some());
        assert!(Canvas::new(1, 400_000).is_some());
        assert!(Canvas::new(800, 500).is_some());
        assert!(Canvas::new(400_001, 1).is_none());
        assert!(Canvas::new(801, 500).is_none());
        assert!(Canvas::new(usize::MAX, 2).is_none());
        assert!(Canvas::new(usize::MAX / 2 + 1, 2).is_none());
        assert_eq!(Canvas::new(0, 2).unwrap().rows(), ["", ""]);
        assert!(Canvas::new(3, 0).unwrap().rows().is_empty());
    }
}
