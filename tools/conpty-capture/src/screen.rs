//! A terminal screen model fed by the pseudo console's VT output.
//!
//! It keeps a main and an alternate grid, scrollback for the main grid, cursor
//! state, DEC/ANSI modes and a log of queries, OSC/DCS strings and sequences it
//! does not interpret. It does not reflow soft-wrapped lines on resize.

use std::collections::BTreeMap;

use anstyle_parse::{Params, Perform};
use serde_json::{json, Value};
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Color {
    #[default]
    Default,
    Index(u8),
    Rgb(u8, u8, u8),
}

impl Color {
    pub fn describe(self) -> String {
        match self {
            Color::Default => String::new(),
            Color::Index(i) => i.to_string(),
            Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Attrs {
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub blink: bool,
    pub inverse: bool,
    pub hidden: bool,
    pub strike: bool,
    pub fg: Color,
    pub bg: Color,
}

impl Attrs {
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        for (on, name) in [
            (self.bold, "bold"),
            (self.dim, "dim"),
            (self.italic, "italic"),
            (self.underline, "underline"),
            (self.blink, "blink"),
            (self.inverse, "inverse"),
            (self.hidden, "hidden"),
            (self.strike, "strike"),
        ] {
            if on {
                parts.push(name.to_string());
            }
        }
        if self.fg != Color::Default {
            parts.push(format!("fg={}", self.fg.describe()));
        }
        if self.bg != Color::Default {
            parts.push(format!("bg={}", self.bg.describe()));
        }
        parts.join(",")
    }

    fn erased(&self) -> Attrs {
        Attrs {
            bg: self.bg,
            ..Attrs::default()
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub text: String,
    /// 1 or 2 for a cell that starts a character, 0 for the right half of a wide one.
    pub width: u8,
    pub attrs: Attrs,
}

impl Cell {
    fn blank(attrs: Attrs) -> Cell {
        Cell {
            text: " ".into(),
            width: 1,
            attrs,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub cells: Vec<Cell>,
    pub wrapped: bool,
}

impl Line {
    fn blank(columns: usize, attrs: Attrs) -> Line {
        Line {
            cells: vec![Cell::blank(attrs); columns],
            wrapped: false,
        }
    }

    pub fn text(&self) -> String {
        let mut s: String = self
            .cells
            .iter()
            .filter(|c| c.width > 0)
            .map(|c| c.text.as_str())
            .collect();
        let trimmed = s.trim_end_matches(' ').len();
        s.truncate(trimmed);
        s
    }

    fn style_runs(&self) -> Vec<(usize, usize, String)> {
        let mut runs: Vec<(usize, usize, String)> = Vec::new();
        for (col, cell) in self.cells.iter().enumerate() {
            let d = cell.attrs.describe();
            if d.is_empty() {
                continue;
            }
            match runs.last_mut() {
                Some((_, end, last)) if *end == col && *last == d => *end = col + 1,
                _ => runs.push((col, col + 1, d)),
            }
        }
        runs
    }

    fn resize(&mut self, columns: usize, attrs: Attrs) {
        self.cells.resize(columns, Cell::blank(attrs));
        if let Some(last) = self.cells.last_mut() {
            if last.width == 2 {
                *last = Cell::blank(attrs);
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Saved {
    row: usize,
    col: usize,
    attrs: Attrs,
    pending_wrap: bool,
    origin: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Replies {
    /// Never answer queries; log them only.
    None,
    /// Answer cursor-position and status reports from this model.
    Cursor,
}

pub struct Screen {
    pub columns: usize,
    pub rows: usize,
    main: Vec<Line>,
    alt: Vec<Line>,
    pub alt_active: bool,
    pub scrollback: Vec<Line>,
    scrollback_limit: usize,
    pub row: usize,
    pub col: usize,
    pending_wrap: bool,
    saved_main: Saved,
    saved_alt: Saved,
    top: usize,
    bottom: usize,
    attrs: Attrs,
    pub dec_modes: BTreeMap<u16, bool>,
    pub ansi_modes: BTreeMap<u16, bool>,
    pub title: String,
    title_stack: Vec<String>,
    pub cursor_style: u16,
    pub kitty_flags: Vec<u16>,
    pub modify_other_keys: Option<Vec<u16>>,
    pub keypad_application: bool,
    tab_stops: Vec<bool>,
    last_char: Option<char>,
    pub bells: u32,
    /// Byte offset of the sequence being processed in the raw stream.
    pub offset: u64,
    pub events: Vec<Value>,
    pub replies: Vec<u8>,
    pub reply_mode: Replies,
    dcs: Option<(String, Vec<u8>)>,
    pub scrolled_total: u64,
}

fn param_list(params: &Params) -> Vec<u16> {
    params
        .iter()
        .map(|p| p.first().copied().unwrap_or(0))
        .collect()
}

fn describe_csi(params: &Params, intermediates: &[u8], action: u8) -> String {
    let mut s = String::from("CSI ");
    let private: String = intermediates
        .iter()
        .filter(|b| matches!(b, b'?' | b'>' | b'<' | b'='))
        .map(|b| *b as char)
        .collect();
    let inter: String = intermediates
        .iter()
        .filter(|b| !matches!(b, b'?' | b'>' | b'<' | b'='))
        .map(|b| *b as char)
        .collect();
    s.push_str(&private);
    let ps: Vec<String> = params
        .iter()
        .map(|p| {
            p.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(":")
        })
        .collect();
    s.push_str(&ps.join(";"));
    s.push_str(&inter);
    s.push(action as char);
    s
}

impl Screen {
    pub fn new(
        columns: usize,
        rows: usize,
        scrollback_limit: usize,
        reply_mode: Replies,
    ) -> Screen {
        let attrs = Attrs::default();
        Screen {
            columns,
            rows,
            main: vec![Line::blank(columns, attrs); rows],
            alt: vec![Line::blank(columns, attrs); rows],
            alt_active: false,
            scrollback: Vec::new(),
            scrollback_limit,
            row: 0,
            col: 0,
            pending_wrap: false,
            saved_main: Saved::default(),
            saved_alt: Saved::default(),
            top: 0,
            bottom: rows - 1,
            attrs,
            dec_modes: BTreeMap::new(),
            ansi_modes: BTreeMap::new(),
            title: String::new(),
            title_stack: Vec::new(),
            cursor_style: 0,
            kitty_flags: Vec::new(),
            modify_other_keys: None,
            keypad_application: false,
            tab_stops: (0..columns).map(|c| c % 8 == 0).collect(),
            last_char: None,
            bells: 0,
            offset: 0,
            events: Vec::new(),
            replies: Vec::new(),
            reply_mode,
            dcs: None,
            scrolled_total: 0,
        }
    }

    pub fn dec(&self, mode: u16) -> bool {
        self.dec_modes
            .get(&mode)
            .copied()
            .unwrap_or(matches!(mode, 7 | 25))
    }

    fn grid(&mut self) -> &mut Vec<Line> {
        if self.alt_active {
            &mut self.alt
        } else {
            &mut self.main
        }
    }

    pub fn visible(&self) -> &Vec<Line> {
        if self.alt_active {
            &self.alt
        } else {
            &self.main
        }
    }

    fn log(&mut self, kind: &str, detail: Value) {
        self.events
            .push(json!({ "offset": self.offset, "kind": kind, "detail": detail }));
    }

    fn origin_mode(&self) -> bool {
        self.dec(6)
    }

    fn clear_wide_at(&mut self, row: usize, col: usize) {
        let attrs = self.attrs.erased();
        let columns = self.columns;
        let line = &mut self.grid()[row];
        if col >= columns {
            return;
        }
        if line.cells[col].width == 0 && col > 0 {
            line.cells[col - 1] = Cell::blank(attrs);
        }
        if line.cells[col].width == 2 && col + 1 < columns {
            line.cells[col + 1] = Cell::blank(attrs);
        }
    }

    fn put_char(&mut self, c: char) {
        let width = c.width().unwrap_or(0);
        if width == 0 {
            let (row, mut col) = if self.pending_wrap {
                (self.row, self.col)
            } else if self.col > 0 {
                (self.row, self.col - 1)
            } else {
                return;
            };
            let line = &mut self.grid()[row];
            if line.cells[col].width == 0 && col > 0 {
                col -= 1;
            }
            line.cells[col].text.push(c);
            return;
        }
        let autowrap = self.dec(7);
        if self.pending_wrap && autowrap {
            let row = self.row;
            self.grid()[row].wrapped = true;
            self.col = 0;
            self.linefeed();
        }
        self.pending_wrap = false;
        if width == 2 && self.col + 1 >= self.columns {
            if autowrap {
                let (row, col) = (self.row, self.col);
                self.clear_wide_at(row, col);
                let attrs = self.attrs.erased();
                self.grid()[row].cells[col] = Cell::blank(attrs);
                self.grid()[row].wrapped = true;
                self.col = 0;
                self.linefeed();
            } else {
                self.col = self.columns.saturating_sub(2);
            }
        }
        if self.ansi_modes.get(&4).copied().unwrap_or(false) {
            self.insert_chars(width);
        }
        let (row, col) = (self.row, self.col);
        self.clear_wide_at(row, col);
        if width == 2 {
            self.clear_wide_at(row, col + 1);
        }
        let attrs = self.attrs;
        let line = &mut self.grid()[row];
        line.cells[col] = Cell {
            text: c.to_string(),
            width: width as u8,
            attrs,
        };
        if width == 2 {
            line.cells[col + 1] = Cell {
                text: String::new(),
                width: 0,
                attrs,
            };
        }
        self.last_char = Some(c);
        if self.col + width >= self.columns {
            self.col = self.columns - 1;
            self.pending_wrap = autowrap;
        } else {
            self.col += width;
        }
    }

    fn push_scrollback(&mut self, line: Line) {
        self.scrollback.push(line);
        self.scrolled_total += 1;
        if self.scrollback.len() > self.scrollback_limit {
            let excess = self.scrollback.len() - self.scrollback_limit;
            self.scrollback.drain(..excess);
        }
    }

    fn scroll_up(&mut self, n: usize) {
        let (top, bottom, columns) = (self.top, self.bottom, self.columns);
        let attrs = self.attrs.erased();
        for _ in 0..n.min(bottom + 1 - top) {
            let line = self.grid().remove(top);
            if !self.alt_active && top == 0 {
                self.push_scrollback(line);
            }
            self.grid().insert(bottom, Line::blank(columns, attrs));
        }
    }

    fn scroll_down(&mut self, n: usize) {
        let (top, bottom, columns) = (self.top, self.bottom, self.columns);
        let attrs = self.attrs.erased();
        for _ in 0..n.min(bottom + 1 - top) {
            self.grid().remove(bottom);
            self.grid().insert(top, Line::blank(columns, attrs));
        }
    }

    fn linefeed(&mut self) {
        self.pending_wrap = false;
        if self.row == self.bottom {
            self.scroll_up(1);
        } else if self.row + 1 < self.rows {
            self.row += 1;
        }
    }

    fn reverse_index(&mut self) {
        self.pending_wrap = false;
        if self.row == self.top {
            self.scroll_down(1);
        } else if self.row > 0 {
            self.row -= 1;
        }
    }

    fn erase_cells(&mut self, row: usize, from: usize, to: usize) {
        let attrs = self.attrs.erased();
        let to = to.min(self.columns);
        if from >= to {
            return;
        }
        self.clear_wide_at(row, from);
        self.clear_wide_at(row, to - 1);
        let line = &mut self.grid()[row];
        for cell in &mut line.cells[from..to] {
            *cell = Cell::blank(attrs);
        }
    }

    fn erase_display(&mut self, mode: u16) {
        let (rows, columns, row, col) = (self.rows, self.columns, self.row, self.col);
        match mode {
            0 => {
                self.erase_cells(row, col, columns);
                self.grid()[row].wrapped = false;
                for r in row + 1..rows {
                    self.erase_cells(r, 0, columns);
                    self.grid()[r].wrapped = false;
                }
            }
            1 => {
                for r in 0..row {
                    self.erase_cells(r, 0, columns);
                    self.grid()[r].wrapped = false;
                }
                self.erase_cells(row, 0, col + 1);
            }
            2 => {
                for r in 0..rows {
                    self.erase_cells(r, 0, columns);
                    self.grid()[r].wrapped = false;
                }
            }
            3 => {
                self.log("scrollback-cleared", json!(self.scrollback.len()));
                self.scrollback.clear();
            }
            _ => {}
        }
    }

    fn erase_line(&mut self, mode: u16) {
        let (row, col, columns) = (self.row, self.col, self.columns);
        match mode {
            0 => {
                self.erase_cells(row, col, columns);
                self.grid()[row].wrapped = false;
            }
            1 => self.erase_cells(row, 0, col + 1),
            2 => {
                self.erase_cells(row, 0, columns);
                self.grid()[row].wrapped = false;
            }
            _ => {}
        }
    }

    fn insert_chars(&mut self, n: usize) {
        let (row, col, columns) = (self.row, self.col, self.columns);
        let attrs = self.attrs.erased();
        self.clear_wide_at(row, col);
        let line = &mut self.grid()[row];
        for _ in 0..n.min(columns - col) {
            line.cells.insert(col, Cell::blank(attrs));
            line.cells.pop();
        }
        if line.cells[columns - 1].width == 2 {
            line.cells[columns - 1] = Cell::blank(attrs);
        }
    }

    fn delete_chars(&mut self, n: usize) {
        let (row, col, columns) = (self.row, self.col, self.columns);
        let attrs = self.attrs.erased();
        self.clear_wide_at(row, col);
        let line = &mut self.grid()[row];
        for _ in 0..n.min(columns - col) {
            line.cells.remove(col);
            line.cells.push(Cell::blank(attrs));
        }
        if line.cells[col].width == 0 {
            line.cells[col] = Cell::blank(attrs);
        }
    }

    fn insert_lines(&mut self, n: usize) {
        if self.row < self.top || self.row > self.bottom {
            return;
        }
        let saved_top = self.top;
        self.top = self.row;
        self.scroll_down(n);
        self.top = saved_top;
        self.col = 0;
    }

    fn delete_lines(&mut self, n: usize) {
        if self.row < self.top || self.row > self.bottom {
            return;
        }
        // Deleted lines never enter scrollback.
        let (top, bottom, columns) = (self.row, self.bottom, self.columns);
        let attrs = self.attrs.erased();
        let grid = self.grid();
        for _ in 0..n.min(bottom + 1 - top) {
            grid.remove(top);
            grid.insert(bottom, Line::blank(columns, attrs));
        }
        self.col = 0;
    }

    fn move_to(&mut self, row: usize, col: usize) {
        self.pending_wrap = false;
        let (min_row, max_row) = if self.origin_mode() {
            (self.top, self.bottom)
        } else {
            (0, self.rows - 1)
        };
        self.row = row.clamp(min_row, max_row);
        self.col = col.min(self.columns - 1);
    }

    fn save_cursor(&mut self) {
        let saved = Saved {
            row: self.row,
            col: self.col,
            attrs: self.attrs,
            pending_wrap: self.pending_wrap,
            origin: self.origin_mode(),
        };
        if self.alt_active {
            self.saved_alt = saved;
        } else {
            self.saved_main = saved;
        }
    }

    fn restore_cursor(&mut self) {
        let saved = if self.alt_active {
            self.saved_alt
        } else {
            self.saved_main
        };
        self.row = saved.row.min(self.rows - 1);
        self.col = saved.col.min(self.columns - 1);
        self.attrs = saved.attrs;
        self.pending_wrap = saved.pending_wrap;
        self.dec_modes.insert(6, saved.origin);
    }

    fn set_alt(&mut self, on: bool, clear: bool) {
        if on == self.alt_active {
            return;
        }
        self.alt_active = on;
        if on && clear {
            let (columns, rows) = (self.columns, self.rows);
            self.alt = vec![Line::blank(columns, Attrs::default()); rows];
        }
    }

    fn set_dec_mode(&mut self, mode: u16, on: bool) {
        match mode {
            1049 => {
                if on {
                    self.save_cursor();
                    self.set_alt(true, true);
                } else {
                    self.set_alt(false, false);
                    self.restore_cursor();
                }
            }
            1047 => self.set_alt(on, true),
            47 => self.set_alt(on, false),
            1048 => {
                if on {
                    self.save_cursor()
                } else {
                    self.restore_cursor()
                }
            }
            6 => {
                self.dec_modes.insert(6, on);
                self.move_to(if on { self.top } else { 0 }, 0);
            }
            _ => {}
        }
        self.dec_modes.insert(mode, on);
        self.log("dec-mode", json!({ "mode": mode, "set": on }));
    }

    fn sgr(&mut self, params: &Params) {
        let list: Vec<Vec<u16>> = params.iter().map(|p| p.to_vec()).collect();
        if list.is_empty() {
            self.attrs = Attrs::default();
            return;
        }
        let mut i = 0;
        while i < list.len() {
            let p = &list[i];
            let code = p[0];
            let extended = |i: &mut usize| -> Option<Color> {
                // Colon form: 38:5:n or 38:2:[cs:]r:g:b; semicolon form consumes following params.
                if p.len() > 1 {
                    return match p[1] {
                        5 if p.len() >= 3 => Some(Color::Index(p[2] as u8)),
                        2 if p.len() >= 5 => {
                            let o = p.len() - 3;
                            Some(Color::Rgb(p[o] as u8, p[o + 1] as u8, p[o + 2] as u8))
                        }
                        _ => None,
                    };
                }
                match list.get(*i + 1).map(|v| v[0]) {
                    Some(5) => {
                        let c = list.get(*i + 2).map(|v| Color::Index(v[0] as u8));
                        *i += 2;
                        c
                    }
                    Some(2) => {
                        let rgb = (list.get(*i + 2), list.get(*i + 3), list.get(*i + 4));
                        *i += 4;
                        match rgb {
                            (Some(r), Some(g), Some(b)) => {
                                Some(Color::Rgb(r[0] as u8, g[0] as u8, b[0] as u8))
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                }
            };
            match code {
                0 => self.attrs = Attrs::default(),
                1 => self.attrs.bold = true,
                2 => self.attrs.dim = true,
                3 => self.attrs.italic = true,
                4 => self.attrs.underline = !(p.len() > 1 && p[1] == 0),
                5 | 6 => self.attrs.blink = true,
                7 => self.attrs.inverse = true,
                8 => self.attrs.hidden = true,
                9 => self.attrs.strike = true,
                21 => self.attrs.underline = true,
                22 => {
                    self.attrs.bold = false;
                    self.attrs.dim = false;
                }
                23 => self.attrs.italic = false,
                24 => self.attrs.underline = false,
                25 => self.attrs.blink = false,
                27 => self.attrs.inverse = false,
                28 => self.attrs.hidden = false,
                29 => self.attrs.strike = false,
                30..=37 => self.attrs.fg = Color::Index((code - 30) as u8),
                38 => {
                    if let Some(c) = extended(&mut i) {
                        self.attrs.fg = c;
                    }
                }
                39 => self.attrs.fg = Color::Default,
                40..=47 => self.attrs.bg = Color::Index((code - 40) as u8),
                48 => {
                    if let Some(c) = extended(&mut i) {
                        self.attrs.bg = c;
                    }
                }
                49 => self.attrs.bg = Color::Default,
                58 => {
                    let _ = extended(&mut i);
                }
                90..=97 => self.attrs.fg = Color::Index((code - 90 + 8) as u8),
                100..=107 => self.attrs.bg = Color::Index((code - 100 + 8) as u8),
                _ => {}
            }
            i += 1;
        }
    }

    fn reply(&mut self, bytes: String) {
        if self.reply_mode != Replies::None {
            self.log("reply", json!(bytes));
            self.replies.extend(bytes.into_bytes());
        }
    }

    pub fn resize(&mut self, columns: usize, rows: usize) {
        let attrs = Attrs::default();
        for alt in [false, true] {
            let cursor_row = if alt == self.alt_active { self.row } else { 0 };
            let grid = if alt { &mut self.alt } else { &mut self.main };
            for line in grid.iter_mut() {
                line.resize(columns, attrs);
            }
            if rows < grid.len() {
                let excess = grid.len() - rows;
                // Keep the cursor row visible: lines above it leave the top first.
                let from_top = (cursor_row + 1).saturating_sub(rows).min(excess);
                let removed: Vec<Line> = grid.drain(..from_top).collect();
                grid.truncate(rows);
                if !alt {
                    for line in removed {
                        self.scrollback.push(line);
                        self.scrolled_total += 1;
                    }
                }
                if alt == self.alt_active {
                    self.row = self.row.saturating_sub(from_top);
                }
            } else {
                while grid.len() < rows {
                    grid.push(Line::blank(columns, attrs));
                }
            }
        }
        for line in self.scrollback.iter_mut() {
            line.resize(columns, attrs);
        }
        self.columns = columns;
        self.rows = rows;
        self.top = 0;
        self.bottom = rows - 1;
        self.row = self.row.min(rows - 1);
        self.col = self.col.min(columns - 1);
        self.pending_wrap = false;
        self.tab_stops = (0..columns).map(|c| c % 8 == 0).collect();
        self.log("resize", json!({ "columns": columns, "rows": rows }));
    }

    pub fn modes_summary(&self) -> Value {
        let mouse: Vec<u16> = [9u16, 1000, 1002, 1003, 1005, 1006, 1015, 1016]
            .into_iter()
            .filter(|m| self.dec(*m))
            .collect();
        let other: BTreeMap<String, bool> = self
            .dec_modes
            .iter()
            .filter(|(m, _)| {
                !matches!(
                    m,
                    1 | 6
                        | 7
                        | 25
                        | 47
                        | 1047
                        | 1048
                        | 1049
                        | 1004
                        | 2004
                        | 2026
                        | 9001
                        | 9
                        | 1000
                        | 1002
                        | 1003
                        | 1005
                        | 1006
                        | 1015
                        | 1016
                )
            })
            .map(|(m, v)| (m.to_string(), *v))
            .collect();
        json!({
            "alternateScreen": self.alt_active,
            "cursorVisible": self.dec(25),
            "bracketedPaste": self.dec(2004),
            "focusReporting": self.dec(1004),
            "applicationCursorKeys": self.dec(1),
            "autowrap": self.dec(7),
            "synchronizedOutput": self.dec(2026),
            "win32InputMode": self.dec(9001),
            "mouse": mouse,
            "kittyKeyboardStack": self.kitty_flags,
            "modifyOtherKeys": self.modify_other_keys,
            "keypadApplication": self.keypad_application,
            "cursorStyle": self.cursor_style,
            "otherDecModes": other,
        })
    }

    pub fn snapshot(&self) -> Value {
        let grid = self.visible();
        let rows: Vec<String> = grid.iter().map(|l| l.text()).collect();
        let mut styles = Vec::new();
        for (r, line) in grid.iter().enumerate() {
            for (start, end, attrs) in line.style_runs() {
                styles.push(json!([r, start, end, attrs]));
            }
        }
        let wrapped: Vec<usize> = grid
            .iter()
            .enumerate()
            .filter(|(_, l)| l.wrapped)
            .map(|(r, _)| r)
            .collect();
        let wide: Vec<Value> = grid
            .iter()
            .enumerate()
            .flat_map(|(r, l)| {
                l.cells
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.width == 2)
                    .map(move |(c, cell)| json!([r, c, cell.text]))
            })
            .collect();
        json!({
            "size": { "columns": self.columns, "rows": self.rows },
            "buffer": if self.alt_active { "alternate" } else { "main" },
            "rows": rows,
            "styles": styles,
            "softWrappedRows": wrapped,
            "wideCells": wide,
            "cursor": { "row": self.row, "col": self.col, "visible": self.dec(25), "pendingWrap": self.pending_wrap },
            "modes": self.modes_summary(),
            "title": self.title,
            "scrollbackLines": self.scrollback.len(),
            "scrolledTotal": self.scrolled_total,
            "bells": self.bells,
        })
    }

    /// Scrollback followed by the main grid, without trailing blank rows.
    pub fn main_transcript(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .scrollback
            .iter()
            .chain(self.main.iter())
            .map(|l| l.text())
            .collect();
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines
    }
}

impl Perform for Screen {
    fn print(&mut self, c: char) {
        self.put_char(c);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            0x07 => self.bells += 1,
            0x08 => {
                self.pending_wrap = false;
                self.col = self.col.saturating_sub(1);
            }
            0x09 => {
                let mut c = self.col + 1;
                while c < self.columns && !self.tab_stops[c] {
                    c += 1;
                }
                self.col = c.min(self.columns - 1);
            }
            0x0a..=0x0c => {
                self.linefeed();
                if self.ansi_modes.get(&20).copied().unwrap_or(false) {
                    self.col = 0;
                }
            }
            0x0d => {
                self.pending_wrap = false;
                self.col = 0;
            }
            0x0e | 0x0f | 0x00 => {}
            other => self.log("unhandled-control", json!(other)),
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: u8) {
        let private = intermediates
            .first()
            .copied()
            .filter(|b| matches!(b, b'?' | b'>' | b'<' | b'='));
        let inter: Vec<u8> = intermediates
            .iter()
            .copied()
            .filter(|b| !matches!(b, b'?' | b'>' | b'<' | b'='))
            .collect();
        let ps = param_list(params);
        let p = |i: usize, default: u16| -> usize {
            match ps.get(i) {
                Some(&0) | None => default as usize,
                Some(&v) => v as usize,
            }
        };
        let seq = describe_csi(params, intermediates, action);
        match (private, inter.as_slice(), action) {
            (None, [], b'@') => self.insert_chars(p(0, 1)),
            (None, [], b'A') => {
                let top = if self.row >= self.top { self.top } else { 0 };
                let r = self.row.saturating_sub(p(0, 1)).max(top);
                self.move_to(r, self.col);
            }
            (None, [], b'B') | (None, [], b'e') => {
                let bottom = if self.row <= self.bottom {
                    self.bottom
                } else {
                    self.rows - 1
                };
                let r = (self.row + p(0, 1)).min(bottom);
                self.pending_wrap = false;
                self.row = r;
            }
            (None, [], b'C') | (None, [], b'a') => {
                self.pending_wrap = false;
                self.col = (self.col + p(0, 1)).min(self.columns - 1);
            }
            (None, [], b'D') => {
                self.pending_wrap = false;
                self.col = self.col.saturating_sub(p(0, 1));
            }
            (None, [], b'E') => {
                let r = (self.row + p(0, 1)).min(self.rows - 1);
                self.move_to(r, 0);
            }
            (None, [], b'F') => {
                let r = self.row.saturating_sub(p(0, 1));
                self.move_to(r, 0);
            }
            (None, [], b'G') | (None, [], b'`') => {
                self.pending_wrap = false;
                self.col = (p(0, 1) - 1).min(self.columns - 1);
            }
            (None, [], b'H') | (None, [], b'f') => {
                let base = if self.origin_mode() { self.top } else { 0 };
                self.move_to(base + p(0, 1) - 1, p(1, 1) - 1);
            }
            (None, [], b'I') => {
                for _ in 0..p(0, 1) {
                    self.execute(0x09);
                }
            }
            (None, [], b'Z') => {
                for _ in 0..p(0, 1) {
                    let mut c = self.col.saturating_sub(1);
                    while c > 0 && !self.tab_stops[c] {
                        c -= 1;
                    }
                    self.col = c;
                }
            }
            (None | Some(b'?'), [], b'J') => self.erase_display(ps.first().copied().unwrap_or(0)),
            (None | Some(b'?'), [], b'K') => self.erase_line(ps.first().copied().unwrap_or(0)),
            (None, [], b'L') => self.insert_lines(p(0, 1)),
            (None, [], b'M') => self.delete_lines(p(0, 1)),
            (None, [], b'P') => self.delete_chars(p(0, 1)),
            (None, [], b'S') => self.scroll_up(p(0, 1)),
            (None, [], b'T') => self.scroll_down(p(0, 1)),
            (None, [], b'X') => {
                let (row, col) = (self.row, self.col);
                let n = p(0, 1);
                self.erase_cells(row, col, col + n);
            }
            (None, [], b'b') => {
                if let Some(c) = self.last_char {
                    for _ in 0..p(0, 1) {
                        self.put_char(c);
                    }
                }
            }
            (None, [], b'd') => {
                let base = if self.origin_mode() { self.top } else { 0 };
                self.move_to(base + p(0, 1) - 1, self.col);
            }
            (None, [], b'g') => match ps.first().copied().unwrap_or(0) {
                0 => {
                    let c = self.col;
                    self.tab_stops[c] = false;
                }
                3 => self.tab_stops.iter_mut().for_each(|t| *t = false),
                _ => {}
            },
            (None, [], b'h') | (None, [], b'l') => {
                for m in &ps {
                    self.ansi_modes.insert(*m, action == b'h');
                    self.log("ansi-mode", json!({ "mode": m, "set": action == b'h' }));
                }
            }
            (Some(b'?'), [], b'h') | (Some(b'?'), [], b'l') => {
                for m in ps.clone() {
                    self.set_dec_mode(m, action == b'h');
                }
            }
            (None, [], b'm') => self.sgr(params),
            (Some(b'>'), [], b'm') => {
                self.modify_other_keys = Some(ps.clone());
                self.log("modify-other-keys", json!(seq));
            }
            (None, [], b'n') => {
                self.log("query", json!(seq));
                match ps.first().copied().unwrap_or(0) {
                    5 => self.reply("\x1b[0n".into()),
                    6 => {
                        let reply = format!("\x1b[{};{}R", self.row + 1, self.col + 1);
                        self.reply(reply);
                    }
                    _ => {}
                }
            }
            (Some(_), [], b'n')
            | (_, [], b'c')
            | (_, [b'$'], b'p')
            | (Some(b'>'), [], b'q')
            | (Some(b'?'), [], b'u') => {
                self.log("query", json!(seq));
            }
            (None, [b'!'], b'p') => {
                self.attrs = Attrs::default();
                self.top = 0;
                self.bottom = self.rows - 1;
                self.dec_modes.insert(25, true);
                self.dec_modes.insert(6, false);
                self.dec_modes.insert(7, true);
                self.ansi_modes.insert(4, false);
                self.log("soft-reset", json!(seq));
            }
            (None, [b' '], b'q') => {
                self.cursor_style = ps.first().copied().unwrap_or(0);
                self.log("cursor-style", json!(self.cursor_style));
            }
            (None, [], b'r') => {
                let top = p(0, 1) - 1;
                let bottom = p(1, self.rows as u16).min(self.rows) - 1;
                if top < bottom {
                    self.top = top;
                    self.bottom = bottom;
                    self.move_to(if self.origin_mode() { top } else { 0 }, 0);
                }
            }
            (None, [], b's') => self.save_cursor(),
            (None, [], b'u') => self.restore_cursor(),
            (Some(b'>'), [], b'u') => {
                self.kitty_flags.push(ps.first().copied().unwrap_or(0));
                self.log("kitty-keyboard", json!(seq));
            }
            (Some(b'<'), [], b'u') => {
                for _ in 0..p(0, 1) {
                    self.kitty_flags.pop();
                }
                self.log("kitty-keyboard", json!(seq));
            }
            (Some(b'='), [], b'u') => {
                let flags = ps.first().copied().unwrap_or(0);
                match self.kitty_flags.last_mut() {
                    Some(top) => *top = flags,
                    None => self.kitty_flags.push(flags),
                }
                self.log("kitty-keyboard", json!(seq));
            }
            (None, [], b't') => match ps.first().copied().unwrap_or(0) {
                22 => {
                    let t = self.title.clone();
                    self.title_stack.push(t);
                    self.log("title-push", json!(seq));
                }
                23 => {
                    if let Some(t) = self.title_stack.pop() {
                        self.title = t;
                    }
                    self.log("title-pop", json!(seq));
                }
                8 => self.log("window-size", json!(seq)),
                _ => self.log("query", json!(seq)),
            },
            _ => self.log("unhandled-csi", json!(seq)),
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        match (intermediates, byte) {
            ([], b'7') => self.save_cursor(),
            ([], b'8') => self.restore_cursor(),
            ([], b'D') => self.linefeed(),
            ([], b'E') => {
                self.linefeed();
                self.col = 0;
            }
            ([], b'M') => self.reverse_index(),
            ([], b'H') => {
                let c = self.col;
                self.tab_stops[c] = true;
            }
            ([], b'=') => self.keypad_application = true,
            ([], b'>') => self.keypad_application = false,
            ([], b'c') => {
                let (columns, rows, limit, mode) = (
                    self.columns,
                    self.rows,
                    self.scrollback_limit,
                    self.reply_mode,
                );
                let events = std::mem::take(&mut self.events);
                let scrollback = std::mem::take(&mut self.scrollback);
                let main = std::mem::take(&mut self.main);
                *self = Screen::new(columns, rows, limit, mode);
                self.events = events;
                // A full reset leaves earlier lines in the host's scrollback.
                self.scrollback = scrollback;
                for line in main {
                    self.scrollback.push(line);
                }
                self.log("full-reset", json!("ESC c"));
            }
            ([b'('], _) | ([b')'], _) | ([b'*'], _) | ([b'+'], _) | ([], b'\\') => {}
            ([b'#'], b'8') => {
                let (columns, rows) = (self.columns, self.rows);
                for r in 0..rows {
                    for c in 0..columns {
                        self.grid()[r].cells[c] = Cell {
                            text: "E".into(),
                            width: 1,
                            attrs: Attrs::default(),
                        };
                    }
                }
            }
            _ => {
                let s: String = intermediates.iter().map(|b| *b as char).collect();
                self.log("unhandled-esc", json!(format!("ESC {s}{}", byte as char)));
            }
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        let parts: Vec<String> = params
            .iter()
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect();
        let number = parts.first().cloned().unwrap_or_default();
        let rest = parts.get(1..).map(|r| r.join(";")).unwrap_or_default();
        match number.as_str() {
            "0" | "2" => {
                self.title = rest.clone();
                self.log("title", json!(rest));
            }
            "1" => {}
            "8" => self.log(
                "osc",
                json!({ "number": 8, "uri": parts.get(2).cloned().unwrap_or_default() }),
            ),
            _ => {
                let mut payload = rest;
                if payload.len() > 200 {
                    let mut cut = 200;
                    while !payload.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    payload.truncate(cut);
                }
                let kind = if payload.contains('?')
                    && matches!(number.as_str(), "4" | "10" | "11" | "12" | "52")
                {
                    "query"
                } else {
                    "osc"
                };
                self.log(kind, json!({ "number": number, "payload": payload }));
            }
        }
    }

    fn hook(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: u8) {
        let mut head = describe_csi(params, intermediates, action);
        head.replace_range(..3, "DCS");
        self.dcs = Some((head, Vec::new()));
    }

    fn put(&mut self, byte: u8) {
        if let Some((_, data)) = &mut self.dcs {
            if data.len() < 512 {
                data.push(byte);
            }
        }
    }

    fn unhook(&mut self) {
        if let Some((head, data)) = self.dcs.take() {
            let body = String::from_utf8_lossy(&data).into_owned();
            self.log("dcs", json!({ "head": head, "body": body }));
        }
    }
}
