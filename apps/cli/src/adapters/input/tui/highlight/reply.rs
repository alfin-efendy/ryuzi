//! A reply's code block in the colours of the reference's reply highlighter (R4,
//! chunk-gkny85dr.js), checked against case (f) of
//! fixtures/terminal/custom-themes-and-highlighting-120x40.json.
//!
//! The language follows Markdown `Pt` (chunk-8ztk2q1k.js, `case"code"`): the block's whole info
//! string if a grammar answers to it, else its leading run of `[\w.+#-]`, else `plaintext`. An
//! info string no grammar answers to is drawn dim on a row of its own before the code, also when
//! its leading run chooses the grammar; with highlighting off every info string is. Message `mr`
//! (chunk-jqy333nh.js) gives a `plaintext` block back unchanged, and Reply `b` gives the text back
//! plain at colour level zero, for a name that resolves to nothing, and when the highlighter
//! fails; none of these reaches the engine.
//!
//! Reply `b` highlights the whole block through the bounded path ([`registry::bounded`]), lines
//! the tree's leaves up with grapheme boundaries (`S`, chunk-598skg2w.js `dAs`), and writes each
//! node's text in the style Reply `d` finds for its scope in the 16-colour map `h`, or `f` for a
//! theme whose name starts with `light` (`v0e`, chunk-3c7s8m3p.js), from the leaves out (`m`).
//! The styles are chalk's (chunk-gsedmfsp.js), and the cells take them as the terminal reads the
//! text the styles write ([`cells`]):
//!
//! - A style opens before its text and closes after it. Inside, each close of one of its own
//!   styles is followed by that style's open again, so a nested colour gives way to the outer
//!   one after it; each line end closes the style and opens it again on the next line.
//! - `r` (`subst`, `title`, `params` and the other scopes mapped to it) is chalk's reset: it
//!   writes `ESC[0m` before and after its text and around each line end. A reset ends every
//!   style that encloses it, so the rest of an enclosing node's text on that line is drawn in the
//!   terminal's default colours (`"Hello, {name}!"` keeps `!"` default).
//! - Text whose scope maps to nothing, and text outside every scope, the spaces between tokens
//!   included, is written with no style of its own: it takes the default, or what an enclosing
//!   node gives it. Case (f) shows some such spaces in the colour of the glyph before them, and
//!   the same leaves elsewhere in the default colour (`function greet` in JavaScript and in
//!   TypeScript): the console host leaves a foreground on a blank cell depending on the frames
//!   before, in Ryuzi's captures too, and the recording compares blank cells by background.
//!
//! A block is highlighted once for each grammar and text: the result is kept, so a reply drawn
//! again at the next frame does not go to the engine again (see [`DRAWN`]).
//!
//! A reply message's blocks share one allowance of work ([`Message`], Message `mr`): once it is
//! spent, later blocks are drawn plain after one dim notice.

use std::cell::RefCell;
use std::collections::HashMap;

use ratatui::style::{Color, Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;

use super::super::theme::Level;
use super::registry;
use super::runtime::{Child, Node, Tokens};

/// A reply's code block, by its place among the reply's code blocks: what the reference keeps a
/// block's result and its work by (Message `mr`, its `fence`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fence(pub(crate) usize);

/// One row of a code block: each character with its style, none for the terminal's default.
pub(crate) type Row = Vec<(char, Option<Style>)>;

/// A code block as a reply draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) fence: Fence,
    /// The info string drawn dim on its own row before the code, when one is.
    pub(crate) label: Option<String>,
    /// The code's rows, one for each line of its text, after the dim [`NOTICE`] when the block
    /// is the first a message's spent allowance leaves plain.
    pub(crate) rows: Vec<Row>,
    /// The work the highlighter charged for the block (Registry `ee`), zero when it did not run.
    pub(crate) spent: usize,
}

/// The code block `text` of `fence`, whose info string is `label`, in the colours of the theme
/// named `theme` at colour `level`; `theme` is none when highlighting is off, as Message `bf`
/// passes no highlighter then.
pub(crate) fn reply_block(
    fence: Fence,
    text: &str,
    label: &str,
    theme: Option<&str>,
    level: Level,
) -> Block {
    let (language, shown) = chosen(label, theme.is_some());
    let plain = |spent| Block {
        fence,
        label: shown.clone(),
        rows: plain_rows(text),
        spent,
    };
    let (Some(theme), Some(canonical)) = (theme, registry::resolve(language)) else {
        return plain(0);
    };
    if canonical == "plaintext" || level == Level::None {
        return plain(0);
    }
    let (tokens, spent) = highlighted(canonical, text);
    let Tokens::Tree(mut tree) = tokens else {
        return plain(spent);
    };
    realign(&mut tree);
    let light = theme.starts_with("light");
    let mut pieces = Vec::new();
    for child in &tree.children {
        pieces.extend(written(child, light));
    }
    Block {
        fence,
        label: shown,
        rows: cells(&pieces),
        spent,
    }
}

/// The work a message may spend on highlighting (Registry `$Sc`, `H + x × v`).
pub(crate) const MESSAGE_WORK: i64 = 4_096 + 50_000 * 24;

/// What Message `mr` writes dim before the first block a spent allowance leaves plain (`ur`).
pub(crate) const NOTICE: &str =
    "Syntax highlighting stops here. This message has more code than is highlighted at once.";

/// The code blocks of one message, as Message `mr` (chunk-jqy333nh.js) highlights them, in fence
/// order: the message starts with [`MESSAGE_WORK`], and each block highlighted is charged the
/// work the highlighter charged for it, also when its result was kept (chunk-tayyysaj.js `fTn`).
/// Once the work left is zero or below, each later block is drawn plain, with colour the first
/// of them after the dim [`NOTICE`]. A block of `plaintext` is never charged and never takes the
/// notice. A fence's block is kept for the message, so the fence asked for again is neither
/// highlighted nor charged again. With highlighting off there is no message highlighter (Message
/// `bf`), and no notice.
pub(crate) struct Message {
    left: i64,
    noticed: bool,
    blocks: HashMap<usize, Block>,
    /// A screen reader reads the message while it streams (Message `bf`, `Qe()` and `streamed`):
    /// a block reaches the highlighter only through [`streamed_gates`].
    streamed: bool,
}

impl Message {
    /// A message's highlighter; `streamed` when a screen reader reads a message still streaming.
    pub(crate) fn new(streamed: bool) -> Self {
        Message {
            left: MESSAGE_WORK,
            noticed: false,
            blocks: HashMap::new(),
            streamed,
        }
    }

    /// The block `text` of `fence` in this message: as [`reply_block`] draws it while the
    /// message has work left.
    pub(crate) fn block(
        &mut self,
        fence: Fence,
        text: &str,
        label: &str,
        theme: Option<&str>,
        level: Level,
    ) -> Block {
        self.block_with(fence, text, label, theme, level, reply_block)
    }

    fn block_with(
        &mut self,
        fence: Fence,
        text: &str,
        label: &str,
        theme: Option<&str>,
        level: Level,
        highlight: impl FnOnce(Fence, &str, &str, Option<&str>, Level) -> Block,
    ) -> Block {
        if theme.is_none() {
            return highlight(fence, text, label, theme, level);
        }
        if let Some(block) = self.blocks.get(&fence.0) {
            return block.clone();
        }
        let (language, shown) = chosen(label, true);
        let canonical = registry::resolve(language);
        let plain = |notice: bool| {
            let mut rows: Vec<Row> = Vec::new();
            if notice {
                let dim = Style::new().add_modifier(Modifier::DIM);
                rows.push(NOTICE.chars().map(|c| (c, Some(dim))).collect());
            }
            rows.extend(plain_rows(text));
            Block {
                fence,
                label: shown.clone(),
                rows,
                spent: 0,
            }
        };
        if canonical == Some("plaintext") {
            return plain(false);
        }
        let spent = self.left <= 0;
        let block = if spent {
            plain(level != Level::None && !self.noticed)
        } else if self.streamed && !streamed_gates(text, canonical) {
            plain(false)
        } else {
            let block = highlight(fence, text, label, theme, level);
            self.left -= i64::try_from(block.spent).unwrap_or(i64::MAX);
            block
        };
        self.noticed |= spent;
        self.blocks.insert(block.fence.0, block.clone());
        block
    }
}

/// Whether a block of a streamed message a screen reader reads reaches the highlighter (Message
/// `bf`): its text starts with a line end, ends with white space, holds "css`" or a control
/// character other than a tab or a line end (`Dr`), or its grammar is none, css, less, scss or
/// stylus (`Br`).
fn streamed_gates(text: &str, canonical: Option<&str>) -> bool {
    let space = |c: char| c.is_whitespace() || c == '\u{feff}';
    let control = |c: char| matches!(c, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}');
    text.starts_with('\n')
        || text.ends_with(space)
        || text.contains("css`")
        || text.contains(control)
        || matches!(canonical, None | Some("css" | "less" | "scss" | "stylus"))
}

/// The language Markdown `Pt` asks for with the info string `label`, highlighting `on` or off,
/// and the info string it draws dim before the code, if any.
fn chosen(label: &str, on: bool) -> (&str, Option<String>) {
    let supported = |name: &str| !name.is_empty() && registry::resolve(name).is_some();
    let language = if on && supported(label) {
        label
    } else if on && supported(leading(label)) {
        leading(label)
    } else {
        "plaintext"
    };
    let shown = (!label.is_empty() && !(on && supported(label))).then(|| label.to_owned());
    (language, shown)
}

/// The rows of `text` with no style.
fn plain_rows(text: &str) -> Vec<Row> {
    text.split('\n')
        .map(|line| line.chars().map(|c| (c, None)).collect())
        .collect()
}

/// The leading run of `[\w.+#-]` of `label` (Markdown `Pt`, `/^[\w.+#-]+/`), which may be empty.
fn leading(label: &str) -> &str {
    let end = label
        .find(|c: char| !(c.is_ascii_alphanumeric() || "_.+#-".contains(c)))
        .unwrap_or(label.len());
    &label[..end]
}

/// The results of the blocks drawn lately, by grammar and text, each with when it was last used,
/// and the bytes of text they hold. A block that streams in leaves a result behind for each
/// length it had; those are dropped first once the texts held pass [`KEPT`].
#[derive(Default)]
struct Drawn {
    results: HashMap<(String, String), (Tokens, usize, u64)>,
    bytes: usize,
    clock: u64,
    #[cfg(test)]
    calls: usize,
}

/// The bytes of text whose results are kept.
const KEPT: usize = 4 << 20;

thread_local! {
    // The shell draws on its own thread, where its engine runs.
    static DRAWN: RefCell<Drawn> = RefCell::default();
}

/// The tree or plain text of `text` in the grammar `canonical`, and the work charged, from the
/// results kept or from the engine.
fn highlighted(canonical: &str, text: &str) -> (Tokens, usize) {
    DRAWN.with_borrow_mut(|drawn| {
        drawn.clock += 1;
        let clock = drawn.clock;
        let key = (canonical.to_owned(), text.to_owned());
        if let Some((tokens, spent, used)) = drawn.results.get_mut(&key) {
            *used = clock;
            return (tokens.clone(), *spent);
        }
        let charged = registry::bounded(canonical, text);
        #[cfg(test)]
        {
            drawn.calls += 1;
        }
        drawn.bytes += text.len();
        drawn
            .results
            .insert(key, (charged.tokens.clone(), charged.spent, clock));
        while drawn.bytes > KEPT && drawn.results.len() > 1 {
            let oldest = drawn
                .results
                .iter()
                .filter(|(_, (_, _, used))| *used != clock)
                .min_by_key(|(_, (_, _, used))| *used)
                .map(|(key, _)| key.clone());
            let Some(oldest) = oldest else { break };
            drawn.results.remove(&oldest);
            drawn.bytes -= oldest.1.len();
        }
        (charged.tokens, charged.spent)
    })
}

/// The blocks the shell's thread has sent to the engine.
#[cfg(test)]
pub(crate) fn engine_calls() -> usize {
    DRAWN.with_borrow(|drawn| drawn.calls)
}

/// Moves the boundaries between the tree's leaves to grapheme boundaries, as Reply `S` does with
/// chunk-598skg2w.js `dAs`: when a boundary may split a grapheme (`YSn`), each grapheme of the
/// whole text goes to the leaf it starts in, and the leaves it passes over are left empty.
fn realign(tree: &mut Node) {
    fn leaves<'a>(node: &'a mut Node, out: &mut Vec<&'a mut String>) {
        for child in &mut node.children {
            match child {
                Child::Text(text) => out.push(text),
                Child::Node(node) => leaves(node, out),
            }
        }
    }
    let mut texts = Vec::new();
    leaves(tree, &mut texts);
    if texts.len() < 2 {
        return;
    }
    let whole: String = texts.iter().map(|text| text.as_str()).collect();
    let units: Vec<u16> = whole.encode_utf16().collect();
    let length = |text: &str| text.encode_utf16().count();
    let mut end = 0;
    let mut safe = true;
    for text in &texts {
        end += length(text);
        safe &= end == 0 || end >= units.len() || unbroken(&units, end);
    }
    if safe {
        return;
    }
    let mut regrouped = vec![String::new(); texts.len()];
    let (mut at, mut ends, mut start) = (0, length(texts[0]), 0);
    for grapheme in whole.graphemes(true) {
        while start >= ends && at < texts.len() - 1 {
            at += 1;
            ends += length(texts[at]);
        }
        regrouped[at].push_str(grapheme);
        start += length(grapheme);
    }
    for (text, new) in texts.into_iter().zip(regrouped) {
        *text = new;
    }
}

/// Whether a boundary before the UTF-16 unit `at` splits nothing (chunk-598skg2w.js `YSn`): not
/// a CR and its LF, and between two units no other unit joins, such as ASCII.
fn unbroken(units: &[u16], at: usize) -> bool {
    let (before, after) = (units[at - 1], units[at]);
    if before < 32 || after < 32 {
        return before != 13 || after != 10;
    }
    let joins_nothing = |unit: u16| {
        matches!(
            unit,
            0..768
                | 19968..=40959
                | 12353..=12438
                | 12443..=12543
                | 12288..=12329
                | 44032..=55203
                | 65281..=65437
                | 931..=1154
                | 910..=929
                | 1162..=1327
                | 7680..=7935
                | 8208..=8231
                | 8592..=8703
                | 9472..=9727
        )
    };
    joins_nothing(before) && joins_nothing(after)
}

/// What a style writes: text, or the parameter of an SGR sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Text(String),
    Sgr(u8),
}

/// A value of Reply `h`: a chalk style, its chain's open and close parameters outermost first,
/// or `r`, chalk's reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paint {
    Chalk(&'static [(u8, u8)]),
    Reset,
}

const BLUE_BRIGHT: Paint = Paint::Chalk(&[(94, 39)]);
const BLUE: Paint = Paint::Chalk(&[(34, 39)]);
const CYAN: Paint = Paint::Chalk(&[(36, 39)]);
const CYAN_DIM: Paint = Paint::Chalk(&[(36, 39), (2, 22)]);
const GREEN: Paint = Paint::Chalk(&[(32, 39)]);
const RED: Paint = Paint::Chalk(&[(31, 39)]);
const YELLOW: Paint = Paint::Chalk(&[(33, 39)]);
const GREY: Paint = Paint::Chalk(&[(90, 39)]);
const ITALIC: Paint = Paint::Chalk(&[(3, 23)]);
const BOLD: Paint = Paint::Chalk(&[(1, 22)]);
const UNDERLINE: Paint = Paint::Chalk(&[(4, 24)]);
const R: Paint = Paint::Reset;

/// Reply `h`, the 16-colour map, in its order. `s` is `blueBright`.
const MAP: [(&str, Paint); 36] = [
    ("keyword", BLUE_BRIGHT),
    ("built_in", CYAN),
    ("type", CYAN_DIM),
    ("literal", BLUE_BRIGHT),
    ("number", GREEN),
    ("regexp", RED),
    ("string", RED),
    ("subst", R),
    ("symbol", R),
    ("class", BLUE_BRIGHT),
    ("function", YELLOW),
    ("title", R),
    ("title.function", YELLOW),
    ("title.class", BLUE_BRIGHT),
    ("params", R),
    ("comment", GREEN),
    ("doctag", GREEN),
    ("meta", GREY),
    ("meta-keyword", R),
    ("meta-string", R),
    ("meta.keyword", R),
    ("meta.string", R),
    ("section", R),
    ("tag", GREY),
    ("name", BLUE_BRIGHT),
    ("attr", CYAN),
    ("attribute", R),
    ("variable", R),
    ("bullet", R),
    ("code", R),
    ("emphasis", ITALIC),
    ("strong", BOLD),
    ("link", UNDERLINE),
    ("quote", R),
    ("addition", GREEN),
    ("deletion", RED),
];

/// The value `scope` takes (Reply `d`): without a leading `hljs-`, the map's value for the scope,
/// or for the scope without its last dotted part, repeatedly; none when nothing matches. Under a
/// light theme the map is `f`, `h` with `blue` for every `blueBright`.
fn paint(scope: &str, light: bool) -> Option<Paint> {
    let mut scope = scope.strip_prefix("hljs-").unwrap_or(scope);
    loop {
        if let Some(&(_, paint)) = MAP.iter().find(|(known, _)| *known == scope) {
            return Some(match paint {
                BLUE_BRIGHT if light => BLUE,
                paint => paint,
            });
        }
        scope = &scope[..scope.rfind('.')?];
    }
}

/// What `child` writes (Reply `m`): its children's text, in the style its scope takes.
fn written(child: &Child, light: bool) -> Vec<Piece> {
    let node = match child {
        Child::Text(text) => return vec![Piece::Text(text.clone())],
        Child::Node(node) => node,
    };
    let mut inner = Vec::new();
    for child in &node.children {
        inner.extend(written(child, light));
    }
    match node.scope.as_deref().and_then(|scope| paint(scope, light)) {
        Some(paint) => styled(paint, inner),
        None => inner,
    }
}

/// `inner` in `paint`, as chalk writes it: nothing for no text; inside, each close of a style of
/// the chain followed by its open, and each line end between the chain's closes and its opens;
/// then the opens, the text and the closes. Reply `r` wraps each line in resets but never
/// reopens a reset inside it. Doing so would double the inner resets at each nesting level.
fn styled(paint: Paint, inner: Vec<Piece>) -> Vec<Piece> {
    let empty = inner
        .iter()
        .all(|piece| *piece == Piece::Text(String::new()));
    if empty {
        return Vec::new();
    }
    let chain: &[(u8, u8)] = match paint {
        Paint::Chalk(chain) => chain,
        Paint::Reset => &[(0, 0)],
    };
    let opens: Vec<Piece> = chain.iter().map(|&(open, _)| Piece::Sgr(open)).collect();
    let closes: Vec<Piece> = chain
        .iter()
        .rev()
        .map(|&(_, close)| Piece::Sgr(close))
        .collect();
    let mut out = opens.clone();
    for piece in inner {
        match piece {
            Piece::Sgr(code) => {
                out.push(Piece::Sgr(code));
                for &(open, close) in chain.iter().rev() {
                    if code != 0 && code == close {
                        out.push(Piece::Sgr(open));
                    }
                }
            }
            Piece::Text(text) => {
                for (index, line) in text.split('\n').enumerate() {
                    if index > 0 {
                        out.extend(closes.iter().cloned());
                        out.push(Piece::Text("\n".into()));
                        out.extend(opens.iter().cloned());
                    }
                    if !line.is_empty() {
                        out.push(Piece::Text(line.to_owned()));
                    }
                }
            }
        }
    }
    out.extend(closes);
    out
}

/// The rows the terminal draws `pieces` as: each character in the style the SGR parameters
/// before it leave, line by line.
fn cells(pieces: &[Piece]) -> Vec<Row> {
    let mut rows = vec![Row::new()];
    let mut style = Style::new();
    for piece in pieces {
        match piece {
            Piece::Sgr(code) => style = sgr(style, *code),
            Piece::Text(text) => {
                for c in text.chars() {
                    if c == '\n' {
                        rows.push(Row::new());
                    } else {
                        let shown = (style != Style::new()).then_some(style);
                        rows.last_mut().expect("one row at least").push((c, shown));
                    }
                }
            }
        }
    }
    rows
}

/// `style` after the SGR parameter `code` the styles write.
fn sgr(style: Style, code: u8) -> Style {
    match code {
        0 => Style::new(),
        1 => style.add_modifier(Modifier::BOLD),
        2 => style.add_modifier(Modifier::DIM),
        3 => style.add_modifier(Modifier::ITALIC),
        4 => style.add_modifier(Modifier::UNDERLINED),
        22 => Style {
            add_modifier: style.add_modifier - Modifier::BOLD - Modifier::DIM,
            ..style
        },
        23 => Style {
            add_modifier: style.add_modifier - Modifier::ITALIC,
            ..style
        },
        24 => Style {
            add_modifier: style.add_modifier - Modifier::UNDERLINED,
            ..style
        },
        30..=37 => style.fg(Color::Indexed(code - 30)),
        90..=97 => style.fg(Color::Indexed(code - 90 + 8)),
        39 => Style { fg: None, ..style },
        _ => style,
    }
}

#[cfg(test)]
mod tests;
