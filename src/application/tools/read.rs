//! The Read tool's result (ADR 0025; fixtures/context/read-tool-results-print.json): a text file
//! as numbered lines from an offset for a limit, an empty file as a reminder, and a picture as an
//! image of its bytes unchanged.

use std::fmt;
use std::path::Path;

use crate::domain::action::Image;

/// What an empty file reads as; not an error.
pub const EMPTY: &str =
    "<system-reminder>Warning: the file exists but the contents are empty.</system-reminder>";

/// What a Read returns for a file's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Text(String),
    Image(Image),
}

/// The Read of the file at `path` whose bytes are `bytes`, from line `offset` (1 when absent)
/// for `limit` lines (all when absent).
pub fn read(path: &Path, bytes: &[u8], offset: Option<u64>, limit: Option<u64>) -> Reading {
    match image(path, bytes) {
        Some(image) => Reading::Image(image),
        None => Reading::Text(lines(&String::from_utf8_lossy(bytes), offset, limit)),
    }
}

/// A text's lines numbered from 1, each number and its line joined by a tab and the lines by LF,
/// from line `offset` for `limit` lines; a final LF gives a last, empty line, and long lines are
/// kept whole. A text with a byte-order mark or CRLF line ends reads without them (not measured).
/// An offset past the last line gives the comparator's reminder (static reading of its bundle,
/// chunk-apeq4vjx.js; not measured).
pub fn lines(text: &str, offset: Option<u64>, limit: Option<u64>) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.is_empty() {
        return EMPTY.to_owned();
    }
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let total = lines.len();
    let start = usize::try_from(offset.unwrap_or(1))
        .unwrap_or(usize::MAX)
        .max(1);
    if start > total {
        return past_the_end(start, total);
    }
    let end = match limit {
        Some(limit) => start
            .saturating_sub(1)
            .saturating_add(usize::try_from(limit).unwrap_or(usize::MAX))
            .min(total),
        None => total,
    };
    lines[start - 1..end]
        .iter()
        .enumerate()
        .map(|(index, line)| format!("{}\t{line}", start + index))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The reminder for a Read from line `offset` of a file whose `total` lines end before it.
pub fn past_the_end(offset: impl fmt::Display, total: usize) -> String {
    format!(
        "<system-reminder>Warning: the file exists but is shorter than the provided offset \
         ({offset}). The file has {total} lines.</system-reminder>"
    )
}

/// The picture a file holds, by its name's extension: its media type from its first bytes, or
/// from the extension when they do not say. Only a PNG is measured.
fn image(path: &Path, bytes: &[u8]) -> Option<Image> {
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    let named = match extension.as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "webp" => "webp",
        _ => return None,
    };
    let sniffed = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        named
    };
    Some(Image {
        media_type: format!("image/{sniffed}"),
        data: base64(bytes),
    })
}

/// `bytes` in base64, the standard alphabet with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let word = chunk.iter().enumerate().fold(0u32, |word, (at, byte)| {
            word | u32::from(*byte) << (16 - 8 * at)
        });
        for at in 0..4 {
            match at <= chunk.len() {
                true => text.push(char::from(ALPHABET[(word >> (18 - 6 * at)) as usize & 63])),
                false => text.push('='),
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// read-tool-results-print.json: offset and limit, the final LF's empty line, the empty file.
    #[test]
    fn lines_are_numbered_from_the_offset_for_the_limit() {
        let ten: String = (1..=10).map(|n| format!("line {n:02}\n")).collect();
        assert_eq!(
            lines(&ten, Some(4), Some(3)),
            "4\tline 04\n5\tline 05\n6\tline 06"
        );
        assert_eq!(lines("alpha\n", None, None), "1\talpha\n2\t");
        assert_eq!(lines("", None, None), EMPTY);
        assert_eq!(lines("a\r\nb", None, None), "1\ta\n2\tb");
        assert_eq!(lines("a\nb", Some(2), Some(10)), "2\tb");
        assert_eq!(
            lines("a\nb", Some(5), None),
            "<system-reminder>Warning: the file exists but is shorter than the provided offset \
             (5). The file has 2 lines.</system-reminder>"
        );
    }

    #[test]
    fn a_picture_reads_as_its_bytes_in_base64() {
        let png = b"\x89PNG\r\n\x1a\nrest";
        assert_eq!(
            read(Path::new(r"D:\p\a.PNG"), png, None, None),
            Reading::Image(Image {
                media_type: "image/png".into(),
                data: "iVBORw0KGgpyZXN0".into(),
            })
        );
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(
            read(Path::new(r"D:\p\a.txt"), b"x", None, None),
            Reading::Text("1\tx".into())
        );
    }
}
