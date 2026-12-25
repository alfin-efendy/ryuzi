//! A tool server's result that is too large for the Model (F11 R16): the limits the variables
//! set, whether a result is over them, what is left of one that is cut, and what the Model is told
//! of a file that holds one whole (fixtures/protocols/mcp-result-limit-print.json,
//! mcp-result-forms-print.json and mcp-result-image-print.json; chunk-3e9cx4es.js). The words
//! around the recorded facts are Ryuzi's own (ADR 0025 as amended by ADR 0079).

use std::path::Path;

use super::bash::{utf16_len, utf16_prefix};
use super::mcp_task::LINE_MOST;
use crate::domain::action::ResultBlock;
use crate::domain::retry::js_integer;

/// The most tokens a result may take when MAX_MCP_OUTPUT_TOKENS gives no number.
const TOKENS: usize = 25_000;
/// The characters a token is taken for.
const PER_TOKEN: usize = 4;
/// The tokens a picture is taken for.
const PICTURE: usize = 1_600;
/// The most characters of text a result holds, whatever its tokens are.
const TEXT: usize = 50_000;
/// As [`TEXT`], where the Provider counts no tokens: a stdio server's one text is saved from
/// 200,000 characters on, and no other result is.
const UNCOUNTED: usize = 199_999;

/// How large a tool server's result may be, and what becomes of a larger one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most tokens it may take.
    tokens: usize,
    /// A larger one is saved in a file. Without this it is cut.
    pub(super) saves: bool,
    /// The Model is told of that file in the shorter words.
    short: bool,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits::read(|_| None)
    }
}

impl Limits {
    /// The limits as the variables `var` reads set them: MAX_MCP_OUTPUT_TOKENS a number above 0,
    /// ENABLE_MCP_LARGE_OUTPUT_FILES off for a false value, and MCP_TRUNCATION_PROMPT_OVERRIDE
    /// the shorter words for any value but `legacy`. They name no product, so they keep the
    /// comparator's names (ADR 0004).
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Limits {
        let tokens = var("MAX_MCP_OUTPUT_TOKENS").map_or(0.0, |value| js_integer(&value));
        let files = var("ENABLE_MCP_LARGE_OUTPUT_FILES").unwrap_or_default();
        let words = var("MCP_TRUNCATION_PROMPT_OVERRIDE").unwrap_or_default();
        Limits {
            tokens: match tokens > 0.0 {
                true => tokens as usize,
                false => TOKENS,
            },
            saves: !matches!(
                files.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            ),
            short: !matches!(words.as_str(), "" | "legacy"),
        }
    }

    /// Whether `blocks` take more tokens than the limit. The Provider is asked through `count`
    /// only where an estimate leaves it open: not up to half the limit, and not when the texts
    /// alone are over four times the limit. The estimate decides when the Provider does not say.
    pub(super) fn exceeded(
        self,
        blocks: &[ResultBlock],
        count: impl FnOnce() -> Option<u64>,
    ) -> bool {
        let texts: usize = texts(blocks)
            .map(|text| (utf16_len(text) + PER_TOKEN / 2) / PER_TOKEN)
            .sum();
        let estimate = texts + PICTURE * pictures(blocks);
        if estimate <= self.tokens / 2 {
            return false;
        }
        texts > self.tokens.saturating_mul(4)
            || count().unwrap_or(estimate as u64) > self.tokens as u64
    }

    /// What is left of a result over the limit: its blocks up to four characters a token, a
    /// picture taken for its tokens or, where that is too much, for its own data; a line in the
    /// place of the pictures that did not fit; and the notice that it was cut.
    pub(super) fn cut(self, blocks: Vec<ResultBlock>) -> Vec<ResultBlock> {
        let mut room = self.tokens.saturating_mul(PER_TOKEN);
        let mut kept = Vec::new();
        let (mut left_out, mut place) = (0, None);
        let mut blocks = blocks.into_iter();
        for block in blocks.by_ref() {
            match block {
                ResultBlock::Text(text) => {
                    let start = utf16_prefix(&text, room);
                    let whole = start.len() == text.len();
                    room -= utf16_len(start);
                    if !start.is_empty() {
                        kept.push(ResultBlock::Text(start.to_owned()));
                    }
                    if !whole {
                        break;
                    }
                }
                ResultBlock::Image(image) => {
                    let sizes = [PICTURE * PER_TOKEN, image.data.len()];
                    match sizes.into_iter().find(|size| *size <= room) {
                        Some(size) => {
                            room -= size;
                            kept.push(ResultBlock::Image(image));
                        }
                        None => {
                            // The line in its place has a length of its own, taken off once.
                            if place.is_none() {
                                place = Some(kept.len());
                                room = room.saturating_sub(left_out_line(1).len());
                            }
                            left_out += 1;
                        }
                    }
                }
            }
        }
        left_out += pictures(blocks.as_slice());
        if left_out > 0 {
            let line = ResultBlock::Text(left_out_line(left_out));
            kept.insert(place.unwrap_or(kept.len()), line);
        }
        kept.push(ResultBlock::Text(format!(
            "\n\n[OUTPUT TRUNCATED - exceeded {} token limit]\n\nOnly the start of the result is \
             above. If the tool can page or filter what it returns, call it again for the part \
             you need. If it cannot, tell the user that you saw a part of the result and that \
             your answer may miss something.",
            self.tokens
        )));
        kept
    }

    /// What the Model is told of a result over the limit whose text `saved` is in the file at
    /// `path`: its size, the path, the format and how to read it. `several` says that the file
    /// holds the JSON of several blocks and not one text.
    pub(super) fn told(self, path: &Path, saved: &str, several: bool) -> String {
        let characters = format!("{} characters", grouped(utf16_len(saved)));
        let (size, format, reading) = if several {
            (
                characters.clone(),
                "JSON array with schema: [{type: string, text: string}]",
                "It is JSON, and each text in it is one line, which the offset and limit of Read \
                 cannot divide. Query it with jq or a short script in Bash, its type and length \
                 first.",
            )
        } else {
            let mut lines: Vec<&str> = saved.split('\n').collect();
            if lines.len() > 1 && lines.last() == Some(&"") {
                lines.pop();
            }
            let (count, noun) = (lines.len(), if lines.len() == 1 { "line" } else { "lines" });
            let divides = count > 1 && lines.iter().all(|line| utf16_len(line) <= LINE_MOST);
            (
                format!("{characters} across {} {noun}", grouped(count)),
                "Plain text",
                match divides {
                    true => {
                        "Read opens it in parts with offset and limit, and Grep finds a word in \
                         it without reading the rest."
                    }
                    false => {
                        "Its lines are too long for the offset and limit of Read. Grep finds a \
                         word in it, and Bash can print it by character range, one part at a time."
                    }
                },
            )
        };
        let then = match self.short {
            true => format!(
                "For a detail, search the file. For the whole of it, have a sub-agent read all \
                 {characters} in parts if you have the Agent tool, and ask it for the exact \
                 passages that matter: the text then stays out of this conversation."
            ),
            false => format!(
                "When the task needs the whole result, as a summary, a review or an analysis \
                 does:\n\
                 - Read the file from its start to its end, one part after another, before you \
                 draw a conclusion.\n\
                 - Keep account of the parts you have read. If you stop early, say how much of \
                 the {characters} you saw.\n\
                 - Answer from what you read, and say what you did not read."
            ),
        };
        format!(
            "The result of this tool is over the token limit ({size}). Ryuzi saved all of it in \
             {}\nContents: {format}\n\n{reading}\n\n{then}",
            path.display()
        )
    }
}

/// Whether the text of `blocks` is too long to send whatever its tokens are: over [`TEXT`]
/// characters where the Provider counts tokens (`counted`), else a stdio server's one text over
/// [`UNCOUNTED`]. A result that still holds a picture is never saved.
pub(super) fn too_long(blocks: &[ResultBlock], counted: bool, stdio: bool) -> bool {
    let most = match (counted, blocks) {
        (true, _) => TEXT,
        (false, [_]) if stdio => UNCOUNTED,
        _ => return false,
    };
    pictures(blocks) == 0 && texts(blocks).map(utf16_len).sum::<usize>() > most
}

/// The line in the place of `count` pictures that did not fit.
fn left_out_line(count: usize) -> String {
    match count {
        1 => "[Image left out: it did not fit in the tool output limit]".to_owned(),
        n => format!("[{n} images left out: they did not fit in the tool output limit]"),
    }
}

fn texts(blocks: &[ResultBlock]) -> impl Iterator<Item = &str> {
    blocks.iter().filter_map(|block| match block {
        ResultBlock::Text(text) => Some(text.as_str()),
        ResultBlock::Image(_) => None,
    })
}

pub(super) fn pictures(blocks: &[ResultBlock]) -> usize {
    blocks.len() - texts(blocks).count()
}

/// `number` with a comma before each group of three digits.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.char_indices() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::Image;

    fn limits(pairs: &[(&str, &str)]) -> Limits {
        Limits::read(|name| {
            let pair = pairs.iter().find(|(key, _)| *key == name)?;
            Some(pair.1.to_owned())
        })
    }

    fn limit(tokens: &str) -> Limits {
        limits(&[("MAX_MCP_OUTPUT_TOKENS", tokens)])
    }

    fn text(characters: usize) -> ResultBlock {
        ResultBlock::Text("x".repeat(characters))
    }

    fn picture(characters: usize) -> ResultBlock {
        ResultBlock::Image(Image {
            media_type: "image/png".into(),
            data: "A".repeat(characters),
        })
    }

    /// Without the Provider's count the estimate says whether a result in between is over: a
    /// count request that fails takes no result away.
    #[test]
    fn the_estimate_decides_when_the_provider_does_not_count() {
        assert!(!limit("25").exceeded(&[text(100)], || None));
        assert!(limit("24").exceeded(&[text(100)], || None));
        assert!(!limit("1700").exceeded(&[text(100), picture(96)], || None));
        assert!(limit("1600").exceeded(&[text(100), picture(96)], || None));
    }

    /// The characters of each block, a picture's as its data's.
    fn sizes(blocks: &[ResultBlock]) -> Vec<(bool, usize)> {
        let size = |block: &ResultBlock| match block {
            ResultBlock::Text(text) => (false, utf16_len(text)),
            ResultBlock::Image(image) => (true, image.data.len()),
        };
        blocks.iter().map(size).collect()
    }

    /// The recordings cut a text before its picture. A picture that comes first stays while its
    /// 1,600 tokens fit, or its own data does, and the others are told in one line where the
    /// first of them was.
    #[test]
    fn a_cut_result_keeps_the_pictures_that_fit() {
        let line = |blocks: &[ResultBlock], at: usize| match &blocks[at] {
            ResultBlock::Text(text) => text.clone(),
            ResultBlock::Image(_) => panic!("a picture at {at}"),
        };
        // 8,000 characters: a picture of 6,400, then 1,600 left for a small one and a text.
        let blocks = vec![picture(90_000), text(100), picture(500), text(5_000)];
        let kept = limit("2000").cut(blocks);
        let first = [(true, 90_000), (false, 100), (true, 500), (false, 1_000)];
        assert_eq!(sizes(&kept)[..4], first);
        assert_eq!(kept.len(), 5);
        assert!(line(&kept, 4).starts_with("\n\n[OUTPUT TRUNCATED - exceeded 2000 token limit]"));

        let blocks = vec![text(10), picture(9_000), text(20), picture(9_000), text(9)];
        let kept = limit("100").cut(blocks);
        assert_eq!(
            line(&kept, 1),
            "[2 images left out: they did not fit in the tool output limit]"
        );
        assert_eq!(sizes(&kept)[2..4], [(false, 20), (false, 9)]);
        assert_eq!(kept.len(), 5);
    }

    /// The line in the place of a left-out picture takes its own length off what a later text
    /// may have, once however many pictures are left out (chunk-3e9cx4es.js `_`).
    #[test]
    fn the_line_for_a_left_out_picture_takes_its_own_room() {
        let line = "[Image left out: it did not fit in the tool output limit]".len();
        let kept = limit("100").cut(vec![picture(9_000), text(1_000)]);
        assert_eq!(sizes(&kept)[..2], [(false, line), (false, 400 - line)]);
        let kept = limit("100").cut(vec![picture(9_000), picture(9_000), text(1_000)]);
        assert_eq!(sizes(&kept)[1], (false, 400 - line));
        // The line can take all that is left.
        let kept = limit("100").cut(vec![text(390), picture(9_000), text(1_000)]);
        assert_eq!(sizes(&kept)[..2], [(false, 390), (false, line)]);
        assert_eq!(kept.len(), 3);
    }

    /// A character of two UTF-16 units that the limit falls inside of is left out whole.
    #[test]
    fn a_cut_splits_no_character() {
        let kept = limit("1").cut(vec![ResultBlock::Text("abc\u{1f600}d".into())]);
        assert_eq!(kept[0], ResultBlock::Text("abc".into()));
        assert_eq!(kept.len(), 2);
    }

    /// A file of short lines is read in parts by line. One long line, or JSON, is not.
    #[test]
    fn the_model_is_told_how_the_saved_file_can_be_read() {
        let path = Path::new("results/a.txt");
        let told = |saved: &str, several| limit("11").told(path, saved, several);
        let lines = "a line\n".repeat(20_000);
        assert!(told(&lines, false).contains("(140,000 characters across 20,000 lines)"));
        assert!(told(&lines, false).contains("Read opens it in parts"));
        let long = format!("{}\nshort", "x".repeat(LINE_MOST + 1));
        assert!(told(&long, false).contains("(80,007 characters across 2 lines)"));
        assert!(told(&long, false).contains("Bash can print it by character range"));
        assert!(told("[]", true).contains("(2 characters)"));
        assert!(told("[]", true).contains("jq"));
    }

    /// Where the Provider counts no tokens, only a stdio server's one text of 200,000 characters
    /// or more is saved.
    #[test]
    fn a_result_without_a_count_is_saved_from_200_000_characters_on() {
        assert!(!too_long(&[text(199_999)], false, true));
        assert!(too_long(&[text(200_000)], false, true));
        assert!(!too_long(&[text(200_000)], false, false));
        assert!(!too_long(&[text(100_000), text(100_000)], false, true));
    }
}
