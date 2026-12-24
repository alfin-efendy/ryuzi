//! The pictures a request carries after a Provider refused one for its size. The Anthropic API
//! refuses a request with many images when one of them is over a limit on a side (3000 pixels),
//! though it takes the same picture in a request with few. Each picture in a user message whose
//! header says a side over the limit is then replaced with a text that names the refusal, and the
//! request goes again; failing that, the pictures of the latest message that carries any. The
//! replaced pictures stay replaced for the rest of the conversation (chunk-apeq4vjx.js, `xar`,
//! `Q2`, `EZt` and `Xxe`; chunk-649j6vtv.js, `WA`). Ryuzi resizes no picture.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use base64::Engine as _;
use regex::Regex;

use super::action::{Content, Image, ToolResult};
use super::session::Message;

/// A picture's width and height in pixels, as its header says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// How often one request goes again with the pictures of the latest message that carries any
/// replaced, after the pictures over the limit were (chunk-apeq4vjx.js, `kXt`).
pub const LATEST_REPLACEMENTS: usize = 3;

/// The base64 characters of a picture its header is looked for in before all of it
/// (chunk-649j6vtv.js, `mZo`).
const HEADER_CHARACTERS: usize = 87_400;

/// The size a picture's first bytes give: a PNG's, a GIF's, a JPEG's first frame's or a WebP's
/// (chunk-649j6vtv.js, `WA`).
pub fn size(bytes: &[u8]) -> Option<Size> {
    let read = |at: usize, count: usize| bytes.get(at..at + count);
    let u16_le = |at| Some(u32::from(u16::from_le_bytes(read(at, 2)?.try_into().ok()?)));
    let u16_be = |at| Some(u32::from(u16::from_be_bytes(read(at, 2)?.try_into().ok()?)));
    let u32_le = |at| Some(u32::from_le_bytes(read(at, 4)?.try_into().ok()?));
    let u32_be = |at| Some(u32::from_be_bytes(read(at, 4)?.try_into().ok()?));
    let u24_le = |at| {
        Some(
            read(at, 3)?
                .iter()
                .rev()
                .fold(0, |n, b| (n << 8) | u32::from(*b)),
        )
    };
    let sized = |width, height| Some(Size { width, height });
    if bytes.len() < 10 {
        return None;
    }
    if bytes.starts_with(b"\x89PNG") && bytes.len() >= 24 {
        return sized(u32_be(16)?, u32_be(20)?);
    }
    if bytes.starts_with(b"GIF") {
        return sized(u16_le(6)?, u16_le(8)?);
    }
    if let Some(at) = jpeg_frame(bytes) {
        return sized(u16_be(at + 7)?, u16_be(at + 5)?);
    }
    if bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    if bytes.len() >= 30 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return match &bytes[12..16] {
            b"VP8 " => sized(u16_le(26)? & 0x3fff, u16_le(28)? & 0x3fff),
            b"VP8L" => {
                let bits = u32_le(21)?;
                sized((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1)
            }
            b"VP8X" => sized(u24_le(24)? + 1, u24_le(27)? + 1),
            _ => None,
        };
    }
    None
}

/// Where a JPEG's first frame header starts, past the segments before it (chunk-649j6vtv.js,
/// `E`).
fn jpeg_frame(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 4 || !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    while at + 9 < bytes.len() {
        if bytes[at] != 0xff {
            at += 1;
            continue;
        }
        let marker = bytes[at + 1];
        if marker == 0xff {
            at += 1;
            continue;
        }
        if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
            return Some(at);
        }
        if (0xd0..=0xd9).contains(&marker) || marker <= 1 {
            at += 2;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        if length < 2 {
            return None;
        }
        at += 2 + length;
    }
    None
}

/// The size `image`'s header says: from its first bytes, or failing that from all of them.
fn image_size(image: &Image) -> Option<Size> {
    let decoded = |text: &str| base64::engine::general_purpose::STANDARD.decode(text).ok();
    (image.data.get(..HEADER_CHARACTERS))
        .and_then(decoded)
        .and_then(|bytes| size(&bytes))
        .or_else(|| size(&decoded(&image.data)?))
}

/// The limit a refusal's `message` names, with the words of the refusal that name it
/// (chunk-apeq4vjx.js, `RZt`).
pub fn dimension_limit(message: &str) -> Option<(u64, &str)> {
    static REFUSAL: OnceLock<Regex> = OnceLock::new();
    let refusal = REFUSAL.get_or_init(|| {
        Regex::new(
            r"base64\.data: (At least one of the image dimensions exceed max allowed size[^:]*: ([0-9]+) pixels)",
        )
        .expect("a valid pattern")
    });
    let found = refusal.captures(message)?;
    let limit = found.get(2)?.as_str().parse().ok()?;
    Some((limit, found.get(1)?.as_str()))
}

/// The text a picture the API refused for `reason` is replaced with: the comparator's, a short
/// functional message that names no product (ADR 0025), with the refusal's words
/// (chunk-apeq4vjx.js, `Xxe`).
pub fn removed(reason: &str) -> String {
    let words = reason.trim_end().trim_end_matches(['"', '}']);
    let words: String = (words.split_whitespace().collect::<Vec<_>>().join(" "))
        .chars()
        .take(200)
        .collect();
    let named = match words.is_empty() {
        true => String::new(),
        false => format!(" ({words})"),
    };
    format!(
        "[Image removed: the API could not process this image{named}. The file may be \
         unsupported or corrupt; do not retry reading it. If you need to inspect it, use a shell \
         command instead.]"
    )
}

/// What tells one picture from another: the length of its base64 bytes and their hash.
type Key = (usize, u64);

fn key(image: &Image) -> Key {
    let mut hasher = DefaultHasher::new();
    image.data.hash(&mut hasher);
    (image.data.len(), hasher.finish())
}

/// The pictures a conversation's requests carry replaced, with the text each is replaced with.
#[derive(Debug, Default)]
pub struct Removed {
    texts: HashMap<Key, String>,
}

impl Removed {
    /// Replaces in `messages` each picture replaced before.
    pub fn apply(&self, messages: &mut [Message]) {
        if self.texts.is_empty() {
            return;
        }
        let lengths: HashSet<usize> = self.texts.keys().map(|key| key.0).collect();
        replace(messages, |image| {
            if !lengths.contains(&image.data.len()) {
                return None;
            }
            self.texts.get(&key(image)).cloned()
        });
    }

    /// Replaces in `messages` each picture whose header says a side over `limit`, refused for
    /// `reason`, and keeps it replaced. Whether one was (chunk-apeq4vjx.js, `Q2`).
    pub fn over(&mut self, messages: &mut [Message], limit: u64, reason: &str) -> bool {
        let text = removed(reason);
        replace(messages, |image| {
            let size = image_size(image)?;
            (u64::from(size.width.max(size.height)) > limit).then(|| self.keep(image, &text))
        })
    }

    /// Replaces the pictures of the latest message in `messages` that carries any, refused for
    /// `reason`, and keeps them replaced. Whether one was (chunk-apeq4vjx.js, `EZt`).
    pub fn latest(&mut self, messages: &mut [Message], reason: &str) -> bool {
        let text = removed(reason);
        messages.iter_mut().rev().any(|message| {
            replace(std::slice::from_mut(message), |image| {
                Some(self.keep(image, &text))
            })
        })
    }

    fn keep(&mut self, image: &Image, text: &str) -> String {
        self.texts.insert(key(image), text.to_owned());
        text.to_owned()
    }
}

/// Replaces each picture of the user messages in `messages` that `with` gives a text for with
/// that text: a pasted picture's block, and a result's picture, whose caption and source stay
/// around the text. Whether one was.
fn replace(messages: &mut [Message], mut with: impl FnMut(&Image) -> Option<String>) -> bool {
    let mut replaced = false;
    for message in messages {
        let Message::UserBlocks(blocks) = message else {
            continue;
        };
        for block in blocks {
            match block {
                Content::Image(image) => {
                    if let Some(text) = with(image) {
                        *block = Content::Text(text);
                        replaced = true;
                    }
                }
                Content::ToolResult(result) => {
                    if let Some(text) = result.image.as_ref().and_then(&mut with) {
                        into_text(result, text);
                        replaced = true;
                    }
                }
                _ => {}
            }
        }
    }
    replaced
}

/// `result` with `text` in place of its picture, as a single text block: between its caption and
/// its source when it has them, which the request carries around the picture.
fn into_text(result: &mut ToolResult, text: String) {
    result.content = match result.content.rsplit_once('\n') {
        Some((caption, source)) => format!("{caption}\n{text}\n{source}"),
        None => text,
    };
    result.image = None;
    result.text_block = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        bytes.extend([8, 6, 0, 0, 0]);
        bytes
    }

    fn at(width: u32, height: u32) -> Option<Size> {
        Some(Size { width, height })
    }

    /// The header probe reads what `WA` reads (chunk-649j6vtv.js): a PNG's IHDR, a GIF's
    /// screen, a JPEG's first frame after the segments before it, and the three WebP chunks;
    /// anything shorter or else is unknown.
    #[test]
    fn a_pictures_size_is_read_from_its_header() {
        assert_eq!(size(&png(3200, 100)), at(3200, 100));
        assert_eq!(size(&png(3200, 100)[..23]), None);
        let mut gif = b"GIF89a".to_vec();
        gif.extend([0x80, 0x0c, 0x64, 0x00]);
        assert_eq!(size(&gif), at(3200, 100));
        // SOI, an APP0 segment of 16 bytes, then a baseline frame: precision, height, width.
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10];
        jpeg.extend([0; 14]);
        jpeg.extend([
            0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x64, 0x0c, 0x80, 0x03, 0, 0,
        ]);
        assert_eq!(size(&jpeg), at(3200, 100));
        // A DHT segment (0xc4) is no frame.
        let mut tables = vec![0xff, 0xd8, 0xff, 0xc4, 0x00, 0x04, 0, 0];
        tables.extend(&jpeg[2..]);
        assert_eq!(size(&tables), at(3200, 100));
        assert_eq!(
            size(&[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0, 0, 0, 0, 0, 0]),
            None
        );
        let webp = |chunk: &[u8], rest: &[u8]| {
            let mut bytes = b"RIFF\0\0\0\0WEBP".to_vec();
            bytes.extend(chunk);
            bytes.extend(rest);
            bytes.resize(30, 0);
            bytes
        };
        let mut lossy = vec![0; 10];
        lossy.extend([0x80, 0x0c, 0x64, 0x00]);
        assert_eq!(size(&webp(b"VP8 ", &lossy)), at(3200, 100));
        // VP8L: the signature byte, then width - 1 and height - 1 in 14 bits each.
        let bits: u32 = 3199 | (99 << 14);
        let mut lossless = vec![0; 5];
        lossless.extend(bits.to_le_bytes());
        assert_eq!(size(&webp(b"VP8L", &lossless)), at(3200, 100));
        let mut extended = vec![0; 8];
        extended.extend([0x7f, 0x0c, 0x00, 0x63, 0x00, 0x00]);
        assert_eq!(size(&webp(b"VP8X", &extended)), at(3200, 100));
        assert_eq!(size(b"not a picture at all"), None);
    }

    const REFUSAL: &str = "messages.53.content.1.image.source.base64.data: At least one of the \
                           image dimensions exceed max allowed size for many-image requests: 3000 \
                           pixels";

    const REASON: &str = "At least one of the image dimensions exceed max allowed size for \
                          many-image requests: 3000 pixels";

    /// The limit and the refusal's words come from the message as `RZt` reads them
    /// (chunk-apeq4vjx.js); another 400 names none.
    #[test]
    fn the_limit_is_read_from_the_refusal() {
        assert_eq!(dimension_limit(REFUSAL), Some((3000, REASON)));
        assert_eq!(
            dimension_limit("prompt is too long: 210000 tokens > 200000 maximum"),
            None
        );
        assert_eq!(
            dimension_limit("messages.1.content.0.image.source.base64.data: image exceeds 5 MB"),
            None
        );
    }

    /// The text is the comparator's, a short functional message that names no product (ADR
    /// 0025), with the refusal's words (chunk-apeq4vjx.js, `Xxe`).
    #[test]
    fn a_removed_picture_names_the_refusal() {
        assert_eq!(
            removed(REASON),
            "[Image removed: the API could not process this image (At least one of the image \
             dimensions exceed max allowed size for many-image requests: 3000 pixels). The file \
             may be unsupported or corrupt; do not retry reading it. If you need to inspect it, \
             use a shell command instead.]"
        );
    }

    fn image(bytes: &[u8]) -> Image {
        Image {
            media_type: "image/png".into(),
            data: base64::engine::general_purpose::STANDARD.encode(bytes),
        }
    }

    fn read(id: &str, bytes: &[u8]) -> Content {
        Content::ToolResult(ToolResult {
            image: Some(image(bytes)),
            ..ToolResult::ran(id, "", None)
        })
    }

    /// A Read's picture, a captioned tool server picture and a pasted one over the limit are
    /// replaced; one at the limit and a reply's blocks are not, and a picture replaced once stays
    /// replaced in a later request of the conversation (chunk-apeq4vjx.js, `Q2`).
    #[test]
    fn pictures_over_the_limit_are_replaced_and_stay_replaced() {
        let text = removed(REASON);
        let captioned = Content::ToolResult(ToolResult {
            image: Some(image(&png(100, 3001))),
            ..ToolResult::ran("mcp", "A chart.\n[Saved to D:\\p\\chart.png]", None)
        });
        let mut messages = vec![
            Message::User("look".into()),
            Message::AssistantBlocks(vec![Content::Text("Reading.".into())]),
            Message::UserBlocks(vec![
                read("wide", &png(3200, 100)),
                read("edge", &png(3000, 3000)),
                captioned,
                Content::Image(image(&png(4000, 10))),
            ]),
        ];
        let mut removed = Removed::default();
        assert!(removed.over(&mut messages, 3000, REASON));
        let Message::UserBlocks(blocks) = &messages[2] else {
            panic!("the results")
        };
        let Content::ToolResult(wide) = &blocks[0] else {
            panic!("a result")
        };
        assert_eq!(
            (wide.image.as_ref(), wide.content.as_str()),
            (None, text.as_str())
        );
        assert!(wide.text_block);
        let Content::ToolResult(edge) = &blocks[1] else {
            panic!("a result")
        };
        assert!(edge.image.is_some());
        let Content::ToolResult(chart) = &blocks[2] else {
            panic!("a result")
        };
        assert_eq!(chart.image, None);
        assert_eq!(
            chart.content,
            format!("A chart.\n{text}\n[Saved to D:\\p\\chart.png]")
        );
        assert_eq!(blocks[3], Content::Text(text.clone()));
        // Nothing more is over the limit.
        assert!(!removed.over(&mut messages, 3000, REASON));
        let mut later = vec![
            Message::UserBlocks(vec![read("again", &png(3200, 100))]),
            Message::UserBlocks(vec![read("other", &png(3300, 100))]),
        ];
        removed.apply(&mut later);
        let Message::UserBlocks(blocks) = &later[0] else {
            panic!("the results")
        };
        assert!(matches!(&blocks[0], Content::ToolResult(r) if r.image.is_none()));
        let Message::UserBlocks(blocks) = &later[1] else {
            panic!("the results")
        };
        assert!(matches!(&blocks[0], Content::ToolResult(r) if r.image.is_some()));
    }

    /// When no header says a side over the limit, the pictures of the latest message that
    /// carries any are replaced, and stay replaced (chunk-apeq4vjx.js, `EZt`).
    #[test]
    fn failing_that_the_latest_pictures_are_replaced() {
        let unknown = b"not a picture at all".to_vec();
        let mut messages = vec![
            Message::UserBlocks(vec![read("first", &unknown)]),
            Message::UserBlocks(vec![read("second", &png(10, 10)), read("third", &unknown)]),
            Message::AssistantBlocks(vec![Content::Text("Seen.".into())]),
        ];
        let mut removed = Removed::default();
        assert!(!removed.over(&mut messages, 3000, REASON));
        assert!(removed.latest(&mut messages, REASON));
        let Message::UserBlocks(blocks) = &messages[1] else {
            panic!("the results")
        };
        assert!(blocks
            .iter()
            .all(|block| matches!(block, Content::ToolResult(r) if r.image.is_none())));
        assert!(matches!(&messages[0], Message::UserBlocks(blocks)
            if matches!(&blocks[0], Content::ToolResult(r) if r.image.is_some())));
        let mut again = vec![Message::UserBlocks(vec![read("second", &png(10, 10))])];
        removed.apply(&mut again);
        assert!(matches!(&again[0], Message::UserBlocks(blocks)
            if matches!(&blocks[0], Content::ToolResult(r) if r.image.is_none())));
        assert!(removed.latest(&mut messages, REASON));
        assert!(!removed.latest(&mut messages, REASON));
    }
}
