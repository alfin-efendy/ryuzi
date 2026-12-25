//! Zip files: the copy of an installed plugin with `RYUZI_PLUGIN_USE_ZIP_CACHE`, which a session
//! unpacks into a folder of its own, and the bundle of a plugin's server
//! (fixtures/extensions/plugin-cache-variables-print.json, zip-* and bundle-*).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};

/// The most an unpacked file may hold, and the most entries it may have.
const MOST_BYTES: u64 = 512 * 1024 * 1024;
const MOST_ENTRIES: usize = 100_000;

const LOCAL: &[u8; 4] = b"PK\x03\x04";
const CENTRAL: &[u8; 4] = b"PK\x01\x02";
const END: &[u8; 4] = b"PK\x05\x06";
const STORED: u16 = 0;
const DEFLATED: u16 = 8;
/// Names are UTF-8.
const UTF8: u16 = 0x800;
/// 1 January 1980, the first date the format has: a copy does not depend on when it was made.
const DATE: u16 = 0x21;

fn broken(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("zip file: {why}"))
}

/// Writes the files below `folder` to the zip file `to`, without the top `.git` and without links.
pub(super) fn write(folder: &Path, to: &Path) -> io::Result<()> {
    let mut files = Vec::new();
    list(folder, "", &mut files)?;
    let mut out = io::BufWriter::new(File::create(to)?);
    let (mut at, mut directory) = (0u32, Vec::new());
    let count = u16::try_from(files.len()).map_err(|_| broken("too many files"))?;
    let small = |size: usize| u32::try_from(size).map_err(|_| broken("too large"));
    for (name, path) in files {
        let content = fs::read(path)?;
        let mut crc = Crc::new();
        crc.update(&content);
        let mut packed = DeflateEncoder::new(Vec::new(), Compression::default());
        packed.write_all(&content)?;
        let packed = packed.finish()?;
        // From the version needed to the length of the extra field.
        let mut shared = Vec::new();
        for short in [20, UTF8, DEFLATED, 0, DATE] {
            shared.extend(short.to_le_bytes());
        }
        shared.extend(crc.sum().to_le_bytes());
        shared.extend(small(packed.len())?.to_le_bytes());
        shared.extend(small(content.len())?.to_le_bytes());
        let length = u16::try_from(name.len()).map_err(|_| broken("a long name"))?;
        shared.extend(length.to_le_bytes());
        shared.extend([0, 0]);
        let record = [LOCAL, shared.as_slice(), name.as_bytes(), &packed].concat();
        out.write_all(&record)?;
        directory.extend(CENTRAL);
        directory.extend(20u16.to_le_bytes());
        directory.extend(shared);
        directory.extend([0; 10]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
        at = at
            .checked_add(small(record.len())?)
            .ok_or_else(|| broken("too large"))?;
    }
    out.write_all(&directory)?;
    out.write_all(END)?;
    out.write_all(&[0; 4])?;
    out.write_all(&count.to_le_bytes())?;
    out.write_all(&count.to_le_bytes())?;
    out.write_all(&small(directory.len())?.to_le_bytes())?;
    out.write_all(&at.to_le_bytes())?;
    out.write_all(&[0; 2])?;
    out.flush()
}

/// The files of `folder` below `prefix`, with the names they have in a zip file, in one order.
fn list(folder: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let kind = entry.file_type()?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if kind.is_symlink() || name == ".git" {
            continue;
        }
        match kind.is_dir() {
            true => list(&entry.path(), &format!("{name}/"), files)?,
            false => files.push((name, entry.path())),
        }
    }
    Ok(())
}

/// Whether `name` stays in the folder it is unpacked to: plain names between slashes. Windows takes
/// the dots and spaces off the end of a name.
fn stays(name: &str) -> bool {
    name.split('/').all(|part| {
        !part.trim_matches(['.', ' ']).is_empty()
            && !part.contains(['\\', ':', '\0'])
            && !part.ends_with(' ')
    })
}

/// The bytes of the zip file `file`, which may not be larger than what it may hold.
pub(super) fn read(file: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = File::open(file)?;
    if file.metadata()?.len() > MOST_BYTES {
        return Err(broken("too large"));
    }
    file.take(MOST_BYTES).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Unpacks the zip file `bytes` into the folder `to`. A file with a name that would leave the
/// folder, or one that holds more than it says, ends it.
pub(super) fn unpack(bytes: &[u8], to: &Path) -> io::Result<()> {
    let slice = |at: usize, length: usize| {
        let end = at.checked_add(length);
        end.and_then(|end| bytes.get(at..end))
            .ok_or_else(|| broken("cut off"))
    };
    let short = |at: usize| slice(at, 2).map(|two| u16::from_le_bytes([two[0], two[1]]));
    let long = |at: usize| {
        slice(at, 4).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]) as usize)
    };
    // The end record has a comment of at most 64 KB after it.
    let tail = bytes.len().saturating_sub(22 + 0xFFFF);
    let end = bytes[tail..].windows(4).rposition(|four| four == END);
    let end = tail + end.ok_or_else(|| broken("no directory"))?;
    let (count, mut at) = (usize::from(short(end + 10)?), long(end + 16)?);
    if count > MOST_ENTRIES || at == 0xFFFF_FFFF {
        return Err(broken("too many files"));
    }
    fs::create_dir_all(to)?;
    let mut total = 0u64;
    for _ in 0..count {
        if slice(at, 4)? != CENTRAL {
            return Err(broken("a broken directory"));
        }
        let (flags, method) = (short(at + 8)?, short(at + 10)?);
        let (crc, packed, size) = (long(at + 16)?, long(at + 20)?, long(at + 24)?);
        let name = slice(at + 46, usize::from(short(at + 28)?))?;
        let name = std::str::from_utf8(name).map_err(|_| broken("an odd name"))?;
        let local = long(at + 42)?;
        at += 46 + name.len() + usize::from(short(at + 30)?) + usize::from(short(at + 32)?);
        let (folder, plain) = match name.strip_suffix('/') {
            Some(plain) => (true, plain),
            None => (false, name),
        };
        if !stays(plain) {
            return Err(broken("a name that leaves the folder"));
        }
        let path = plain
            .split('/')
            .fold(to.to_path_buf(), |path, part| path.join(part));
        if folder {
            fs::create_dir_all(path)?;
            continue;
        }
        total += size as u64;
        if flags & 1 != 0 || total > MOST_BYTES {
            return Err(broken("a file that is encrypted or too large"));
        }
        if slice(local, 4)? != LOCAL {
            return Err(broken("a file that is not there"));
        }
        let names = usize::from(short(local + 26)?) + usize::from(short(local + 28)?);
        let data = slice(local + 30 + names, packed)?;
        let mut content = Vec::new();
        match method {
            STORED => content.extend(data),
            DEFLATED => {
                let mut unpacked = DeflateDecoder::new(data).take(size as u64 + 1);
                unpacked.read_to_end(&mut content)?;
            }
            _ => return Err(broken("an unknown compression")),
        }
        let mut found = Crc::new();
        found.update(&content);
        if content.len() != size || found.sum() as usize != crc {
            return Err(broken("a damaged file"));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)?;
    }
    Ok(())
}

/// The folder of this session for the plugins that are kept as zip files.
struct Session {
    folder: PathBuf,
    /// Where each zip file is unpacked.
    unpacked: HashMap<PathBuf, PathBuf>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// The folder that the zip file `zip` of the plugin `key` is unpacked to for this session.
pub(super) fn for_session(key: &str, zip: &Path) -> io::Result<PathBuf> {
    let mut session = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
    let session = match &mut *session {
        Some(session) => session,
        none => {
            let name = format!("ryuzi-plugin-session-{}", random_hex(8));
            let folder = std::env::temp_dir().join(name);
            private_folder(&folder)?;
            none.insert(Session {
                folder,
                unpacked: HashMap::new(),
            })
        }
    };
    if let Some(folder) = session.unpacked.get(zip) {
        return Ok(folder.clone());
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@');
    let key: String = key
        .chars()
        .map(|c| if plain(c) { c } else { '-' })
        .collect();
    let folder = session.folder.join(format!("{key}-{}", random_hex(4)));
    if let Err(error) = read(zip).and_then(|bytes| unpack(&bytes, &folder)) {
        let _ = fs::remove_dir_all(&folder);
        return Err(error);
    }
    session.unpacked.insert(zip.to_owned(), folder.clone());
    Ok(folder)
}

/// Makes a folder that only this user reads.
fn private_folder(folder: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(folder)
    }
    #[cfg(not(unix))]
    fs::create_dir(folder)
}

fn random_hex(bytes: usize) -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut random = vec![0u8; bytes];
    let _ = SystemRandom::new().fill(&mut random);
    random.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Deletes what this session unpacked. Its plugins have no files after this.
pub(super) fn end_session() {
    let mut session = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(session) = session.take() {
        let _ = fs::remove_dir_all(session.folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    #[test]
    fn a_folder_comes_back_from_its_zip_file_without_its_repository() {
        let scratch = Scratch::new("zip-copy");
        let from = scratch.0.join("plugin");
        fs::create_dir_all(from.join("commands/deep")).unwrap();
        fs::create_dir_all(from.join(".git")).unwrap();
        fs::write(from.join(".git/HEAD"), "x").unwrap();
        let long = "Hello. ".repeat(10_000);
        fs::write(from.join("commands/deep/hello.md"), &long).unwrap();
        fs::write(from.join("commands/empty.md"), "").unwrap();
        let zip = scratch.0.join("1.0.0.zip");
        write(&from, &zip).unwrap();
        assert!(fs::metadata(&zip).unwrap().len() < long.len() as u64);
        let to = scratch.0.join("back");
        unpack(&fs::read(&zip).unwrap(), &to).unwrap();
        let read = |name: &str| fs::read_to_string(to.join(name)).unwrap();
        assert_eq!(read("commands/deep/hello.md"), long);
        assert_eq!(read("commands/empty.md"), "");
        assert!(!to.join(".git").exists());
    }

    #[test]
    fn a_name_that_leaves_the_folder_or_a_damaged_file_ends_it() {
        for name in ["a", "a/b.md", ".mcp.json", "a b"] {
            assert!(stays(name), "{name}");
        }
        for name in [
            "", "/a", "a//b", "../a", "a/../b", "a\\b", "C:/a", "a:b", ".", "...", ".. ./a",
        ] {
            assert!(!stays(name), "{name}");
        }
        let scratch = Scratch::new("zip-broken");
        let from = scratch.0.join("plugin");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("ab"), "content").unwrap();
        let zip = scratch.0.join("a.zip");
        write(&from, &zip).unwrap();
        let bytes = fs::read(&zip).unwrap();
        let to = scratch.0.join("back");
        let mut leaves = bytes.clone();
        let at = bytes.windows(2).rposition(|two| two == b"ab").unwrap();
        leaves[at..at + 2].copy_from_slice(b"..");
        assert!(unpack(&leaves, &to).is_err());
        let mut damaged = bytes.clone();
        damaged[34] ^= 1;
        assert!(unpack(&damaged, &to).is_err());
        assert!(unpack(&bytes[..bytes.len() - 30], &to).is_err());
        assert!(unpack(&bytes, &to).is_ok());
    }

    #[test]
    fn a_zip_file_larger_than_what_it_may_hold_is_not_read() {
        let scratch = Scratch::new("zip-large");
        let zip = scratch.0.join("a.zip");
        fs::write(&zip, "PK").unwrap();
        assert_eq!(read(&zip).unwrap(), b"PK");
        let file = File::options().write(true).open(&zip).unwrap();
        file.set_len(MOST_BYTES + 1).unwrap();
        assert!(read(&zip).is_err());
    }
}
