//! The pictures a conversation carries. A picture that a Read, a tool server or a paste brings in
//! is first fitted to the reference's limits: one over 2000 pixels on a side is scaled down, and
//! one over 512,000 bytes is sent as a JPEG (chunk-2x0z8mdn.js `sln`, `jJo`, `pUa` and `nLe`;
//! chunk-70dq0r75.js `bT`; ADR 0095). The rules are here; the codec that applies them is an
//! adapter's.
//!
//! A request a Provider refused for a picture's size is sent again: the Anthropic API refuses a
//! request with many images when one of them is over a limit on a side (3000 pixels), though it
//! takes the same picture in a request with few. Each picture in a user message whose header says
//! a side over the limit is then replaced with a text that names the refusal, and the request goes
//! again; failing that, the pictures of the latest message that carries any. The replaced pictures
//! stay replaced for the rest of the conversation (chunk-apeq4vjx.js, `xar`, `Q2`, `EZt` and
//! `Xxe`; chunk-649j6vtv.js, `WA`). That covers a picture brought in before it was fitted, as an
//! older journal holds.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use base64::Engine as _;
use regex::Regex;

use super::action::{Content, Image, ResultBlock, ToolResult};
use super::context::size_text;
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

/// How often one request goes again with the pictures at its error's `paths` replaced
/// (chunk-apeq4vjx.js, `jir`).
pub const LISTED_REPLACEMENTS: usize = 2;

/// What tells one picture from another, in this process and in a journal: the length of its
/// base64 bytes and their SHA-256 in hex.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub length: usize,
    pub sha256: String,
}

impl Key {
    /// The key of the picture whose bytes in base64 are `data`.
    pub fn of(data: &str) -> Key {
        let digest = ring::digest::digest(&ring::digest::SHA256, data.as_bytes());
        Key {
            length: data.len(),
            sha256: digest.as_ref().iter().map(|b| format!("{b:02x}")).collect(),
        }
    }
}

/// The pictures of a refused request that its error points at, as the adapter found them in the
/// request it sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pointed {
    /// Those at the error's `paths`, when it lists them.
    pub listed: Option<Listed>,
    /// The one at the path the error's message names.
    pub named: Option<Key>,
}

/// The pictures an error lists as too large, and the longest side it says a picture may have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub pictures: Vec<Key>,
    pub max_side: u64,
}

/// Pictures a request went again without, with the words of the refusal that each one's text
/// names. A journal keeps it, so that a reopened Session replaces them again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    pub pictures: Vec<Key>,
    pub reason: String,
}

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

/// The largest width and height of a picture a conversation carries: the reference's for a Model
/// it has no limits of its own for (chunk-70dq0r75.js `bT`, `maxWidth` and `maxHeight`;
/// chunk-h430v4g9.js `bu`).
pub const LIMIT: Size = Size {
    width: 2000,
    height: 2000,
};

/// The base64 characters past which a picture that cannot be decoded cannot be sent
/// (chunk-70dq0r75.js `bT.maxBase64Size`, 5 MiB).
pub const MOST_BASE64: usize = 5_242_880;

/// The bytes past which a fitted picture is sent as the JPEG of the best quality that fits in them
/// (chunk-70dq0r75.js `jie`; chunk-2x0z8mdn.js `qI` and `pUa`).
pub const BUDGET: usize = 512_000;

/// The quality of a scaled JPEG. The reference leaves it to its codec's default, which its source
/// does not give; 80 is the first of its own JPEG qualities (chunk-2x0z8mdn.js `sln`). Not
/// measured.
pub const QUALITY: u8 = 80;

/// A picture format the reference sends (chunk-2x0z8mdn.js `se`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl Format {
    /// The format a picture's first bytes say (chunk-649j6vtv.js `Sw`).
    pub fn of(bytes: &[u8]) -> Option<Format> {
        match bytes {
            [0x89, b'P', b'N', b'G', ..] => Some(Format::Png),
            [0xff, 0xd8, 0xff, ..] => Some(Format::Jpeg),
            [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some(Format::Gif),
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(Format::Webp),
            _ => None,
        }
    }

    pub fn media_type(self) -> &'static str {
        match self {
            Format::Png => "image/png",
            Format::Jpeg => "image/jpeg",
            Format::Gif => "image/gif",
            Format::Webp => "image/webp",
        }
    }
}

/// `side * most / over`, rounded half up as `Math.round` rounds a positive number.
fn scaled(side: u32, most: u32, over: u32) -> u32 {
    (f64::from(side) * f64::from(most) / f64::from(over)).round() as u32
}

/// The size a picture of `size` is scaled to: each side over [`LIMIT`] brought down to it, the
/// other side scaled with it and rounded, half up (chunk-2x0z8mdn.js `jJo`). The note gives this
/// size.
pub fn fitted(size: Size) -> Size {
    let Size {
        mut width,
        mut height,
    } = size;
    if width > LIMIT.width {
        height = scaled(height, LIMIT.width, width);
        width = LIMIT.width;
    }
    if height > LIMIT.height {
        width = scaled(width, LIMIT.height, height);
        height = LIMIT.height;
    }
    Size { width, height }
}

/// The pixels a picture of `original` is drawn at to fit inside `fitted`: both sides divided by the
/// larger of their two ratios and rounded, so one side may come out a pixel short of `fitted`
/// (the codec's `fit: "inside"`, chunk-2x0z8mdn.js `sln`; a 2600x2000 PNG was sent at 1999x1538,
/// tests/fixtures/context/read-tool-results-more-print.json). Neither side is less than a pixel.
pub fn drawn(original: Size, fitted: Size) -> Size {
    let ratio = (f64::from(original.width) / f64::from(fitted.width))
        .max(f64::from(original.height) / f64::from(fitted.height));
    let side = |side: u32| ((f64::from(side) / ratio).round() as u32).max(1);
    Size {
        width: side(original.width),
        height: side(original.height),
    }
}

/// The format a scaled picture is encoded in: a JPEG and a WebP keep theirs, a PNG and a GIF become
/// a PNG (chunk-2x0z8mdn.js `ue`).
pub fn output(format: Format) -> Format {
    match format {
        Format::Jpeg | Format::Webp => format,
        Format::Png | Format::Gif => Format::Png,
    }
}

/// What the Model is told beside a picture: where it was saved, and, when it was scaled, its size
/// before and as it is shown with the ratio of the widths, to two decimals with a tie rounded up
/// as `toFixed` rounds it (chunk-2x0z8mdn.js `nLe`; chunk-12m9sbwe.js `Qxt`). None when there is
/// neither.
pub fn note(original: Size, displayed: Size, source: Option<&str>) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(source) = source {
        parts.push(format!("source: {source}"));
    }
    if original != displayed {
        let hundredths =
            (f64::from(original.width) * 100.0 / f64::from(displayed.width)).round() as u64;
        parts.push(format!(
            "original {}x{}, displayed at {}x{}. Multiply coordinates by {}.{:02} to map to \
             original image.",
            original.width,
            original.height,
            displayed.width,
            displayed.height,
            hundredths / 100,
            hundredths % 100
        ));
    }
    (!parts.is_empty()).then(|| format!("[Image: {}]", parts.join(", ")))
}

/// The JPEG of a picture whose `bytes` are over [`BUDGET`], at the best quality the reference's
/// search finds within it: 90, then halving the qualities left five times; failing that, the
/// smallest encode, or none when no encode is smaller than `bytes` (chunk-2x0z8mdn.js `pUa`).
/// `encode` gives the JPEG at a quality, none when it fails; `jpeg` says whether `bytes` are one.
pub fn within_budget(
    bytes: &[u8],
    jpeg: bool,
    mut encode: impl FnMut(u8) -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    // The smallest encode so far, if one is smaller than the picture.
    let mut smallest: Option<Vec<u8>> = None;
    let mut keep = |encoded: &[u8]| {
        if encoded.len() < smallest.as_ref().map_or(bytes.len(), Vec::len) {
            smallest = Some(encoded.to_vec());
        }
    };
    let mut high = 90;
    if !jpeg {
        if let Some(encoded) = encode(90) {
            if encoded.len() <= BUDGET {
                return Some(encoded);
            }
            keep(&encoded);
        }
        high = 89;
    }
    let (mut low, mut best) = (1, None);
    for _ in 0..5 {
        let quality = (low + high) / 2;
        let encoded = encode(quality);
        if let Some(encoded) = &encoded {
            keep(encoded);
        }
        match encoded {
            Some(encoded) if encoded.len() <= BUDGET => {
                best = Some(encoded);
                low = quality + 1;
            }
            _ => high = quality - 1,
        }
        if low > high {
            break;
        }
    }
    best.or(smallest)
}

/// Whether a picture the codec could not decode goes as it is: when its header gives a size within
/// [`LIMIT`] and its base64 is within [`MOST_BASE64`]; else the reason it cannot be sent, as the
/// reference words it with Ryuzi for the product (chunk-2x0z8mdn.js `sln` and `fe`). `damaged`
/// says the codec found the bytes broken, as opposed to a picture too large for it to decode.
pub fn undecoded(bytes: &[u8], damaged: bool) -> Result<(), String> {
    let Some(header) = size(bytes) else {
        return Err(
            "Unable to resize image \u{2014} image processing is unavailable and \
                    dimensions could not be read from the file header. Please convert the image \
                    to PNG, JPEG, GIF, or WebP."
                .to_owned(),
        );
    };
    let base64 = (bytes.len() * 4).div_ceil(3);
    let over = header.width > LIMIT.width || header.height > LIMIT.height;
    if base64 <= MOST_BASE64 && !over {
        return Ok(());
    }
    let limit = format!("{}x{}px", LIMIT.width, LIMIT.height);
    let (raw, base64, most) = (
        size_text(bytes.len() as u64),
        size_text(base64 as u64),
        size_text(MOST_BASE64 as u64),
    );
    Err(match (damaged, over) {
        (true, over) => {
            let why = if over {
                format!(
                    "at {}x{}px it is over the {limit} limit",
                    header.width, header.height
                )
            } else {
                format!("it is over the {most} API limit ({raw} raw, {base64} base64)")
            };
            format!(
                "Unable to resize image \u{2014} its pixels could not be decoded (the file may be \
                 damaged, or use an encoding Ryuzi cannot read), and {why}, so it cannot be sent. \
                 Re-save it as a PNG or JPEG and try again."
            )
        }
        (false, true) => format!(
            "Unable to resize image \u{2014} dimensions exceed the {limit} limit and image \
             processing failed. Please resize the image to reduce its pixel dimensions."
        ),
        (false, false) => format!(
            "Unable to resize image ({raw} raw, {base64} base64). The image exceeds the {most} \
             API limit and compression failed. Please resize the image manually or use a smaller \
             image."
        ),
    })
}

/// A picture fitted to the limits: its bytes, its size, and the size it is shown at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fitted {
    pub bytes: Vec<u8>,
    pub original: Size,
    pub displayed: Size,
}

impl Fitted {
    /// The picture as a request carries it, its media type from its bytes (chunk-649j6vtv.js
    /// `fWe`).
    pub fn image(&self) -> Image {
        Image {
            media_type: Format::of(&self.bytes)
                .map_or("image/png", Format::media_type)
                .to_owned(),
            data: base64::engine::general_purpose::STANDARD.encode(&self.bytes),
        }
    }

    /// What the Model is told beside it ([`note`]).
    pub fn note(&self, source: Option<&str>) -> Option<String> {
        note(self.original, self.displayed, source)
    }
}

/// What fits a picture's bytes to the limits: the fitted picture when it changed, none when the
/// picture goes as it is, or the reason it cannot be sent.
pub type Fit = fn(bytes: &[u8]) -> Result<Option<Fitted>, String>;

/// The [`Fit`] of effects without a codec: every picture goes as it is.
pub fn as_it_is(_bytes: &[u8]) -> Result<Option<Fitted>, String> {
    Ok(None)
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

/// The reason a picture the error's `paths` list is refused for, in Ryuzi's words: it names the
/// longest side the error allows.
pub fn over_side(max_side: u64) -> String {
    format!("a side of it is over {max_side} pixels")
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

/// The pictures a conversation's requests carry replaced, with the text each is replaced with.
#[derive(Debug, Default)]
pub struct Removed {
    texts: HashMap<Key, String>,
    /// Those replaced since [`Removed::taken`] last took them.
    fresh: Vec<Key>,
}

impl Removed {
    /// The pictures newly replaced since the last call.
    pub fn taken(&mut self) -> Vec<Key> {
        std::mem::take(&mut self.fresh)
    }

    /// Keeps `removal`'s pictures replaced, as the Session that made it did.
    pub fn again(&mut self, removal: &Removal) {
        let text = removed(&removal.reason);
        for key in &removal.pictures {
            self.texts.insert(key.clone(), text.clone());
        }
    }

    /// Replaces in `messages` each picture replaced before.
    pub fn apply(&self, messages: &mut [Message]) {
        if self.texts.is_empty() {
            return;
        }
        let lengths: HashSet<usize> = self.texts.keys().map(|key| key.length).collect();
        replace(messages, |image| {
            if !lengths.contains(&image.data.len()) {
                return None;
            }
            self.texts.get(&Key::of(&image.data)).cloned()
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

    /// Replaces in `messages` each picture of `pictures`, refused for `reason`, and keeps it
    /// replaced. Whether one was (chunk-apeq4vjx.js, `AZt` and `bZt`).
    pub fn these(&mut self, messages: &mut [Message], pictures: &[Key], reason: &str) -> bool {
        let text = removed(reason);
        replace(messages, |image| {
            pictures
                .contains(&Key::of(&image.data))
                .then(|| self.keep(image, &text))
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
        let key = Key::of(&image.data);
        self.fresh.push(key.clone());
        self.texts.insert(key, text.to_owned());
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
                Content::ToolResult(result) if !result.blocks.is_empty() => {
                    let mut changed = false;
                    for block in &mut result.blocks {
                        if let ResultBlock::Image(image) = block {
                            if let Some(text) = with(image) {
                                *block = ResultBlock::Text(text);
                                changed = true;
                            }
                        }
                    }
                    if changed {
                        replaced = true;
                        // `content` is the texts of the blocks joined, which the requests that
                        // send no blocks carry, and `image` the first picture still sent.
                        result.content = result
                            .blocks
                            .iter()
                            .filter_map(|block| match block {
                                ResultBlock::Text(text) => Some(text.as_str()),
                                ResultBlock::Image(_) => None,
                            })
                            .collect::<Vec<_>>()
                            .join("\n");
                        let first = result.pictures().next().cloned();
                        result.image = first;
                        result.text_block = true;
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

    fn sized(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    /// The four formats by their first bytes, as `Sw` tells them (chunk-649j6vtv.js), with their
    /// media types; anything else, or too short, is none.
    #[test]
    fn a_pictures_format_is_read_from_its_first_bytes() {
        let cases: [(&[u8], Option<Format>); 8] = [
            (b"\x89PNG\r\n\x1a\n", Some(Format::Png)),
            (&[0xff, 0xd8, 0xff, 0xe0], Some(Format::Jpeg)),
            (b"GIF87a", Some(Format::Gif)),
            (b"GIF89a", Some(Format::Gif)),
            (b"RIFF\0\0\0\0WEBPVP8 ", Some(Format::Webp)),
            (b"GIF88a", None),
            (b"\x89PN", None),
            (b"<html><body>", None),
        ];
        for (bytes, format) in cases {
            assert_eq!(Format::of(bytes), format, "{bytes:?}");
        }
        let types = [Format::Png, Format::Jpeg, Format::Gif, Format::Webp].map(Format::media_type);
        assert_eq!(
            types,
            ["image/png", "image/jpeg", "image/gif", "image/webp"]
        );
    }

    /// `jJo` (chunk-2x0z8mdn.js): a width over 2000 comes down to 2000 first and the height with
    /// it, rounded half up; then a height still over 2000; a picture within the limit keeps its
    /// size.
    #[test]
    fn a_side_over_the_limit_is_brought_down_to_it_with_the_other_side() {
        let cases = [
            (sized(3200, 100), sized(2000, 63)),
            (sized(2600, 2000), sized(2000, 1538)),
            (sized(3000, 1200), sized(2000, 800)),
            (sized(100, 3200), sized(63, 2000)),
            (sized(2500, 5000), sized(1000, 2000)),
            (sized(2001, 2001), sized(2000, 2000)),
            (sized(2000, 2000), sized(2000, 2000)),
            (sized(1, 1), sized(1, 1)),
        ];
        for (size, expected) in cases {
            assert_eq!(fitted(size), expected, "{size:?}");
        }
    }

    /// The codec draws inside the fitted size with both sides divided by the larger ratio: the
    /// recorded 2600x2000 PNG went out at 1999x1538 under a note of 2000x1538
    /// (read-tool-results-more-print.json); where the ratios agree the sizes do.
    #[test]
    fn a_scaled_picture_is_drawn_inside_its_fitted_size() {
        let cases = [
            (sized(2600, 2000), sized(1999, 1538)),
            (sized(3200, 100), sized(2000, 63)),
            (sized(3000, 1200), sized(2000, 800)),
            (sized(100, 3200), sized(63, 2000)),
        ];
        for (size, expected) in cases {
            assert_eq!(drawn(size, fitted(size)), expected, "{size:?}");
        }
    }

    /// `ue` (chunk-2x0z8mdn.js): a scaled JPEG stays a JPEG and a WebP a WebP; a PNG and a GIF are
    /// encoded as a PNG.
    #[test]
    fn a_scaled_picture_keeps_its_format_but_a_gif_becomes_a_png() {
        let formats = [Format::Png, Format::Jpeg, Format::Gif, Format::Webp].map(output);
        assert_eq!(
            formats,
            [Format::Png, Format::Jpeg, Format::Png, Format::Webp]
        );
    }

    /// `nLe` (chunk-2x0z8mdn.js) with the recorded note of a scaled Read
    /// (read-tool-results-more-print.json), the source of a tool server's picture before it, and
    /// the ratio to two decimals with a tie rounded up, as `toFixed` rounds it.
    #[test]
    fn the_model_is_told_the_source_and_the_size_before_scaling() {
        assert_eq!(
            note(sized(2600, 2000), sized(2000, 1538), None).as_deref(),
            Some(
                "[Image: original 2600x2000, displayed at 2000x1538. Multiply coordinates by \
                 1.30 to map to original image.]"
            )
        );
        assert_eq!(
            note(sized(3200, 100), sized(2000, 63), Some(r"D:\r\a.png")).as_deref(),
            Some(
                r"[Image: source: D:\r\a.png, original 3200x100, displayed at 2000x63. Multiply coordinates by 1.60 to map to original image.]"
            )
        );
        assert_eq!(
            note(sized(2250, 10), sized(2000, 9), None).as_deref(),
            Some(
                "[Image: original 2250x10, displayed at 2000x9. Multiply coordinates by 1.13 to \
                 map to original image.]"
            )
        );
        assert_eq!(
            note(sized(10, 10), sized(10, 10), Some("b.png")).as_deref(),
            Some("[Image: source: b.png]")
        );
        assert_eq!(note(sized(10, 10), sized(10, 10), None), None);
    }

    /// `pUa` (chunk-2x0z8mdn.js) with a fake encoder whose JPEG length is a function of the
    /// quality: a PNG tries 90 first, then halves 1..89 five times and keeps the last quality that
    /// fit; a JPEG halves 1..90 at once; a quality 90 that fits is taken at once; with nothing that
    /// fits the smallest encode is kept, and none when no encode is smaller than the picture.
    #[test]
    fn a_picture_over_the_budget_becomes_the_best_jpeg_within_it() {
        let search = |bytes: usize, jpeg: bool, length: fn(usize) -> usize| {
            let mut tried = Vec::new();
            let found = within_budget(&vec![0; bytes], jpeg, |quality| {
                tried.push(quality);
                Some(vec![0; length(usize::from(quality))])
            });
            (found.map(|found| found.len()), tried)
        };
        // 51 * 10,000 is within 512,000 and 52 * 10,000 is not; five halvings stop at 50.
        assert_eq!(
            search(900_000, false, |quality| quality * 10_000),
            (Some(500_000), vec![90, 45, 67, 56, 50, 53])
        );
        assert_eq!(
            search(900_000, true, |quality| quality * 10_000),
            (Some(500_000), vec![45, 68, 56, 50, 53])
        );
        assert_eq!(
            search(900_000, false, |quality| quality * 5_000),
            (Some(450_000), vec![90])
        );
        // Every quality is over: the smallest encode is kept.
        let over = |quality| BUDGET + quality * 1_000;
        assert_eq!(
            search(900_000, true, over),
            (Some(514_000), vec![45, 22, 11, 5, 2])
        );
        // No encode is smaller than the picture: it stays as it is.
        assert_eq!(search(513_000, true, over).0, None);
        let failing = within_budget(&[0; 600_000], false, |_| None);
        assert_eq!(failing, None);
    }

    /// The fallback of `sln` (chunk-2x0z8mdn.js) when the codec cannot decode a picture: its
    /// header within the limit and its base64 within 5 MB lets it go as it is; an unreadable
    /// header, a side over the limit or too many bytes is refused with the reference's words,
    /// Ryuzi named for the product (`fe`).
    #[test]
    fn a_picture_the_codec_cannot_decode_goes_as_it_is_only_within_the_limits() {
        let mut broken = png(2000, 2000);
        broken.resize(40, 0);
        assert_eq!(undecoded(&broken, true), Ok(()));
        let mut wide = png(3200, 100);
        wide.resize(40, 0);
        assert_eq!(
            undecoded(&wide, true),
            Err(
                "Unable to resize image \u{2014} its pixels could not be decoded (the file may be \
                 damaged, or use an encoding Ryuzi cannot read), and at 3200x100px it is over the \
                 2000x2000px limit, so it cannot be sent. Re-save it as a PNG or JPEG and try \
                 again."
                    .to_owned()
            )
        );
        assert_eq!(
            undecoded(&wide, false),
            Err(
                "Unable to resize image \u{2014} dimensions exceed the 2000x2000px limit and \
                 image processing failed. Please resize the image to reduce its pixel dimensions."
                    .to_owned()
            )
        );
        // 3,932,161 bytes are 5,242,882 base64 characters, two over 5 MB.
        let mut heavy = png(100, 100);
        heavy.resize(3_932_161, 0);
        assert_eq!(
            undecoded(&heavy, true),
            Err(
                "Unable to resize image \u{2014} its pixels could not be decoded (the file may be \
                 damaged, or use an encoding Ryuzi cannot read), and it is over the 5MB API limit \
                 (3.8MB raw, 5MB base64), so it cannot be sent. Re-save it as a PNG or JPEG and \
                 try again."
                    .to_owned()
            )
        );
        assert_eq!(
            undecoded(&heavy, false),
            Err(
                "Unable to resize image (3.8MB raw, 5MB base64). The image exceeds the 5MB API \
                 limit and compression failed. Please resize the image manually or use a smaller \
                 image."
                    .to_owned()
            )
        );
        assert_eq!(
            undecoded(b"not a picture at all", true),
            Err(
                "Unable to resize image \u{2014} image processing is unavailable and dimensions \
                 could not be read from the file header. Please convert the image to PNG, JPEG, \
                 GIF, or WebP."
                    .to_owned()
            )
        );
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

    /// A tool server's result of two pictures with the second over the limit: only the second
    /// is replaced, in its place among the blocks, and the first stays a picture. The result
    /// still says its text and its first picture the way a result of one picture does.
    #[test]
    fn one_of_two_pictures_of_a_result_is_replaced_alone() {
        let text = removed(REASON);
        let (small, wide) = (image(&png(10, 10)), image(&png(3200, 100)));
        let result = ToolResult {
            blocks: vec![
                ResultBlock::Image(small.clone()),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Text("BETWEEN".into()),
                ResultBlock::Image(wide),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ],
            image: Some(small.clone()),
            ..ToolResult::ran("mcp", "[Image: source: one.png]\nBETWEEN", None)
        };
        let mut messages = vec![Message::UserBlocks(vec![Content::ToolResult(result)])];
        let mut removed = Removed::default();
        assert!(removed.over(&mut messages, 3000, REASON));
        let Message::UserBlocks(blocks) = &messages[0] else {
            panic!("the results")
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!("a result")
        };
        assert_eq!(
            result.blocks,
            [
                ResultBlock::Image(small.clone()),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Text("BETWEEN".into()),
                ResultBlock::Text(text.clone()),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ]
        );
        assert_eq!(result.image, Some(small));
        // The text the chat, Cloud Code and Gemini requests send is the blocks' texts joined,
        // the replacement in its place.
        assert_eq!(
            result.content,
            format!("[Image: source: one.png]\nBETWEEN\n{text}\n[Image: source: two.png]")
        );
    }

    /// When the first of two pictures is replaced, `image` is the one still sent: the second.
    #[test]
    fn the_first_picture_of_a_result_is_replaced_and_the_second_becomes_its_image() {
        let (wide, small) = (image(&png(3200, 100)), image(&png(10, 10)));
        let result = ToolResult {
            blocks: vec![
                ResultBlock::Image(wide.clone()),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Image(small.clone()),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ],
            image: Some(wide),
            ..ToolResult::ran(
                "mcp",
                "[Image: source: one.png]\n[Image: source: two.png]",
                None,
            )
        };
        let mut messages = vec![Message::UserBlocks(vec![Content::ToolResult(result)])];
        assert!(Removed::default().over(&mut messages, 3000, REASON));
        let Message::UserBlocks(blocks) = &messages[0] else {
            panic!("the results")
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!("a result")
        };
        assert_eq!(result.image, Some(small));
        assert_eq!(
            result.content,
            format!(
                "{}\n[Image: source: one.png]\n[Image: source: two.png]",
                removed(REASON)
            )
        );
    }

    /// A result of one picture, as a tool server's now holds it: replaced, it says what the one
    /// before the blocks said, the removal between its caption and its source.
    #[test]
    fn the_one_picture_of_a_result_of_blocks_is_replaced_as_a_result_without_them() {
        let wide = image(&png(3200, 100));
        let blocks = vec![
            ResultBlock::Text("CAPTION".into()),
            ResultBlock::Image(wide.clone()),
            ResultBlock::Text("[Image: source: one.png]".into()),
        ];
        let with_blocks = ToolResult {
            blocks,
            image: Some(wide.clone()),
            ..ToolResult::ran("mcp", "CAPTION\n[Image: source: one.png]", None)
        };
        let without = ToolResult {
            image: Some(wide),
            ..ToolResult::ran("mcp", "CAPTION\n[Image: source: one.png]", None)
        };
        let mut results = [with_blocks, without].map(|result| {
            let mut messages = vec![Message::UserBlocks(vec![Content::ToolResult(result)])];
            assert!(Removed::default().over(&mut messages, 3000, REASON));
            let Message::UserBlocks(blocks) = messages.remove(0) else {
                panic!("the results")
            };
            let Content::ToolResult(result) = blocks.into_iter().next().unwrap() else {
                panic!("a result")
            };
            result
        });
        let [with_blocks, without] = &mut results;
        assert_eq!(with_blocks.image, None);
        assert_eq!(with_blocks.content, without.content);
        assert_eq!(
            with_blocks.content,
            format!("CAPTION\n{}\n[Image: source: one.png]", removed(REASON))
        );
    }

    /// The API names one of the two pictures of a result as refused: that one is replaced, the
    /// other is not, and a conversation built again replaces the same one and no other.
    #[test]
    fn a_refusal_that_names_one_of_two_pictures_replaces_that_one() {
        let (first, second) = (image(&png(10, 10)), image(&png(20, 20)));
        let result = || ToolResult {
            blocks: vec![
                ResultBlock::Image(first.clone()),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Image(second.clone()),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ],
            image: Some(first.clone()),
            ..ToolResult::ran(
                "mcp",
                "[Image: source: one.png]\n[Image: source: two.png]",
                None,
            )
        };
        let blocks_of = |messages: &[Message]| match &messages[0] {
            Message::UserBlocks(blocks) => match &blocks[0] {
                Content::ToolResult(result) => result.clone(),
                _ => panic!("a result"),
            },
            _ => panic!("the results"),
        };
        let mut messages = vec![Message::UserBlocks(vec![Content::ToolResult(result())])];
        let mut kept = Removed::default();
        assert!(kept.these(&mut messages, &[Key::of(&second.data)], REASON));
        let now = blocks_of(&messages);
        assert_eq!(now.blocks[0], ResultBlock::Image(first.clone()));
        assert_eq!(now.blocks[2], ResultBlock::Text(removed(REASON)));
        assert_eq!(now.image, Some(first.clone()));
        let mut again = vec![Message::UserBlocks(vec![Content::ToolResult(result())])];
        kept.apply(&mut again);
        assert_eq!(blocks_of(&again).blocks, now.blocks);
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
