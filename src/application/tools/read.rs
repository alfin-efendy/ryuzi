//! The Read tool's result (ADR 0025; fixtures/context/read-tool-results-print.json and
//! read-tool-results-more-print.json): numbered lines, an empty-file reminder, a picture
//! or an error for a binary file or too much text.

use std::fmt;
use std::io::{self, Read};
use std::path::Path;

use crate::domain::action::Image;

/// What an empty file reads as; not an error.
pub const EMPTY: &str =
    "<system-reminder>Warning: the file exists but the contents are empty.</system-reminder>";

const TEXT_LIMIT: u64 = 256 * 1024;
// Assume an empty 200k window with Rme's reserve and dH's buffer (chunk-apeq4vjx.js).
// c3o floors 167,000 * 0.7. JavaScript's binary64 0.7 is 6,305,039,478,318,694 / 2^53,
// so the product stays just below 116,900 even after rounding, giving 116,899 tokens.
const REMAINING: u128 = 200_000 - 20_000 - 13_000;
const ROOM_TOKENS: u64 = (REMAINING * 6_305_039_478_318_694 / (1 << 53)) as u64;
// xzi multiplies by the fixture Model's 3 bytes per token (chunk-48dbct1s.js tv)
// and then by 3, giving 1,052,091 bytes. Live context and token counting are omitted.
const LARGE_LIMIT: u64 = ROOM_TOKENS * 3 * 3;

/// J2t only caps whole text reads. An offset alone still reads to the end.
pub fn byte_limit(path: &Path, limit: Option<u64>, allow_large: bool) -> Option<u64> {
    if limit.is_some()
        || image_format(path).is_some()
        || path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ipynb") || ext.eq_ignore_ascii_case("pdf"))
    {
        return None;
    }
    Some(if allow_large { LARGE_LIMIT } else { TEXT_LIMIT })
}

/// Check the open file before loading it (chunk-m10az2rm.js iht), then probe
/// at most one extra byte in case it grew after the size check.
pub fn load(file: impl Read, size: u64, cap: u64) -> io::Result<Vec<u8>> {
    if size > cap {
        return Err(too_large(size, cap));
    }
    let mut bytes = Vec::new();
    file.take(cap + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > cap {
        return Err(too_large(bytes.len() as u64, cap));
    }
    Ok(bytes)
}

fn too_large(size: u64, cap: u64) -> io::Error {
    // u7e only suggests a retry when the raised limit can accommodate the file.
    let hint = if cap == TEXT_LIMIT && size <= LARGE_LIMIT {
        "To read it anyway, up to what still fits in your context, call Read again with \
         allow_large: true — only if you genuinely need all of it or the user asked for the whole file."
    } else {
        "Even with allow_large, this is more than fits in the context you have left this turn \
         (other large reads in the same turn share that room)."
    };
    io::Error::new(
        io::ErrorKind::FileTooLarge,
        format!(
            "File content ({}) exceeds maximum allowed size ({}). Use offset and limit \
             parameters to read specific portions of the file, or search for specific content \
             instead of reading the whole file. {hint}",
            text_size(size),
            text_size(cap)
        ),
    )
}

/// Read checks a binary extension before opening the file (chunk-apeq4vjx.js validateInput,
/// chunk-z262zky7.js CW). Pictures and PDFs have their own handling (chunk-0a6z623j.js Vye).
pub fn binary_error(path: &Path) -> Option<String> {
    const BINARY: [&str; 121] = [
        "png", "jpg", "jpeg", "gif", "bmp", "ico", "webp", "tiff", "tif", "heic", "heif", "avif",
        "psd", "ai", "eps", "mp4", "mov", "avi", "mkv", "webm", "wmv", "flv", "m4v", "mpeg", "mpg",
        "mp3", "wav", "ogg", "flac", "aac", "m4a", "wma", "aiff", "opus", "zip", "tar", "gz",
        "bz2", "7z", "rar", "xz", "z", "tgz", "iso", "zst", "lz4", "whl", "exe", "dll", "so",
        "dylib", "bin", "o", "a", "obj", "lib", "app", "msi", "deb", "rpm", "dmg", "apk", "pdf",
        "doc", "docx", "docm", "dotx", "dotm", "xls", "xlsx", "xlsm", "xlsb", "xltx", "xltm",
        "ppt", "pptx", "pptm", "ppsx", "ppsm", "potx", "potm", "odt", "ods", "odp", "numbers",
        "epub", "ttf", "otf", "woff", "woff2", "eot", "pyc", "pyo", "class", "jar", "war", "ear",
        "node", "wasm", "rlib", "sqlite", "sqlite3", "db", "mdb", "idx", "parquet", "feather",
        "npy", "npz", "pickle", "sketch", "fig", "xd", "blend", "3ds", "max", "swf", "fla",
        "lockb", "dat", "data",
    ];
    // CW uses the last dot even in ".bin". Vye and the message use extname,
    // which is empty for a lone dot followed by a suffix.
    let (_, suffix) = path.file_name()?.to_str()?.rsplit_once('.')?;
    let suffix = suffix.to_ascii_lowercase();
    if !BINARY.contains(&suffix.as_str()) {
        return None;
    }
    let extension = match path.extension() {
        None => String::new(),
        Some(_) if suffix == "pdf" || image_format(path).is_some() => return None,
        Some(_) => format!(".{suffix}"),
    };
    // qY's special image hint is inactive in this build (chunk-rnghnfh5.js LWn).
    Some(format!(
        "<tool_use_error>This tool cannot read binary files. The file appears to be a binary \
         {extension} file. Use a skill for this file type if one is available, or a shell \
         command or script that can read the format.</tool_use_error>"
    ))
}

/// What a Read returns for a file's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Text(String),
    Image(Image),
}

/// The Read of the file at `path` whose bytes are `bytes`, from line `offset` (1 when absent)
/// for `limit` lines (all when absent).
#[cfg(test)]
pub fn read(path: &Path, bytes: &[u8], offset: Option<u64>, limit: Option<u64>) -> Reading {
    read_selected(path, bytes, offset, limit, |_, _, _| {})
}

pub(super) fn read_selected(
    path: &Path,
    bytes: &[u8],
    offset: Option<u64>,
    limit: Option<u64>,
    capture: impl FnOnce(&[&str], usize, usize),
) -> Reading {
    if let Some(image) = image(path, bytes) {
        return Reading::Image(image);
    }
    Reading::Text(selected(
        &String::from_utf8_lossy(bytes),
        offset,
        limit,
        capture,
    ))
}

/// Sizes in the Read error start at 256KB. Sn in chunk-6nn04yv7.js rounds half up
/// before deciding whether to move to the next unit.
fn text_size(bytes: u64) -> String {
    let rounded = |unit: usize| (bytes as f64 * 10.0 / unit as f64).round() / 10.0;
    for (unit, suffix) in [(1024, "KB"), (1024 * 1024, "MB")] {
        let size = rounded(unit);
        if size < 1024.0 {
            return format!("{size}{suffix}");
        }
    }
    format!("{}GB", rounded(1024 * 1024 * 1024))
}

/// A text's lines numbered from 1, each number and its line joined by a tab and the lines by LF,
/// from line `offset` for `limit` lines; a final LF gives a last, empty line, and long lines are
/// kept whole. A text with a byte-order mark or CRLF line ends reads without them (not measured).
/// An offset past the last line gives the comparator's reminder (static reading of its bundle,
/// chunk-apeq4vjx.js; not measured).
pub fn lines(text: &str, offset: Option<u64>, limit: Option<u64>) -> String {
    selected(text, offset, limit, |_, _, _| {})
}

fn selected(
    text: &str,
    offset: Option<u64>,
    limit: Option<u64>,
    capture: impl FnOnce(&[&str], usize, usize),
) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.is_empty() {
        capture(&[], 1, 0);
        return EMPTY.to_owned();
    }
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let total = lines.len();
    let start = usize::try_from(offset.unwrap_or(1))
        .unwrap_or(usize::MAX)
        .max(1);
    if start > total {
        capture(&[], start, total);
        return past_the_end(start, total);
    }
    let end = match limit {
        Some(limit) => start
            .saturating_sub(1)
            .saturating_add(usize::try_from(limit).unwrap_or(usize::MAX))
            .min(total),
        None => total,
    };
    capture(&lines[start - 1..end], start, total);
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

fn image_format(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    Some(match extension.as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "webp" => "webp",
        _ => return None,
    })
}

/// The picture a file holds, by its name's extension: its media type from its first bytes, or
/// from the extension when they do not say. Only a PNG is measured.
fn image(path: &Path, bytes: &[u8]) -> Option<Image> {
    let named = image_format(path)?;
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
    fn read_growth_stops_one_byte_over() {
        let mut file = io::Cursor::new(vec![b'x'; 512 * 1024]);
        let result = load(&mut file, 1024, 262_144);
        assert_eq!(file.position(), 262_145);
        assert!(result
            .unwrap_err()
            .to_string()
            .starts_with("File content (256KB) exceeds"));
    }

    #[test]
    fn read_binary_suffixes_and_dotfiles() {
        // CW classifies the last suffix, validateInput displays extname instead.
        let hint = "Use a skill for this file type if one is available, or a shell \
                    command or script that can read the format.";
        // Keep the expected set independent of binary_error (chunk-z262zky7.js, fUa and CW).
        let suffixes = "png jpg jpeg gif bmp ico webp tiff tif heic heif avif psd ai eps
            mp4 mov avi mkv webm wmv flv m4v mpeg mpg mp3 wav ogg flac aac m4a wma aiff opus
            zip tar gz bz2 7z rar xz z tgz iso zst lz4 whl exe dll so dylib bin o a obj lib app
            msi deb rpm dmg apk pdf doc docx docm dotx dotm xls xlsx xlsm xlsb xltx xltm ppt
            pptx pptm ppsx ppsm potx potm odt ods odp numbers epub ttf otf woff woff2 eot pyc
            pyo class jar war ear node wasm rlib sqlite sqlite3 db mdb idx parquet feather npy
            npz pickle sketch fig xd blend 3ds max swf fla lockb dat data";
        let suffixes: std::collections::BTreeSet<_> = suffixes.split_whitespace().collect();
        assert_eq!(suffixes.len(), 121);
        for suffix in suffixes {
            let upper = suffix.to_ascii_uppercase();
            let dotfile = format!(".{upper}");
            assert!(binary_error(Path::new(&dotfile))
                .unwrap_or_else(|| panic!("{dotfile}"))
                .contains("a binary  file."));
            let name = format!("test.tar.{upper}");
            if matches!(suffix, "png" | "jpg" | "jpeg" | "gif" | "webp" | "pdf") {
                assert_eq!(binary_error(Path::new(&name)), None, "{name}");
                continue;
            }
            assert_eq!(
                binary_error(Path::new(&name)).unwrap(),
                format!(
                    "<tool_use_error>This tool cannot read binary files. The file appears \
                     to be a binary .{suffix} file. {hint}</tool_use_error>"
                )
            );
        }
        for name in ["a.bin.txt", ".env"] {
            assert_eq!(binary_error(Path::new(name)), None);
        }
    }

    #[test]
    fn read_size_limit_uses_raw_bytes_and_rounds_the_displayed_size() {
        // chunk-m10az2rm.js iht checks the file before numbering. chunk-6nn04yv7.js
        // Sn rounds to the nearest tenth, rounding a tie up, before choosing the unit.
        let mut bytes = vec![b'x'; 256 * 1024];
        assert!(load(bytes.as_slice(), bytes.len() as u64, TEXT_LIMIT).is_ok());
        for (size, shown) in [(256 * 1024 + 256, "256.3KB"), (1024 * 1024 - 1, "1MB")] {
            bytes.resize(size, b'x');
            let error = load(bytes.as_slice(), size as u64, TEXT_LIMIT)
                .unwrap_err()
                .to_string();
            assert!(
                error.starts_with(&format!("File content ({shown})")),
                "{error}"
            );
        }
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
