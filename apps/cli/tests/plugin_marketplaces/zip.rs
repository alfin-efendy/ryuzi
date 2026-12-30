//! Zip files for the replays: one written with its entries stored, and the entries of any.

use std::io::Read;

use flate2::read::DeflateDecoder;
use flate2::Crc;
use serde_json::{Map, Value};

/// A zip file with `files`, uncompressed, in their order.
pub fn written(files: &Map<String, Value>) -> Vec<u8> {
    let (mut bytes, mut directory) = (Vec::new(), Vec::new());
    for (name, content) in files {
        let content = content.as_str().unwrap().as_bytes();
        let mut crc = Crc::new();
        crc.update(content);
        let size = (content.len() as u32).to_le_bytes();
        // From the version needed to the length of the extra field.
        let mut shared = vec![20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0];
        shared.extend(crc.sum().to_le_bytes());
        shared.extend([size, size].concat());
        shared.extend((name.len() as u32).to_le_bytes());
        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(&shared);
        directory.extend([0; 10]);
        directory.extend((bytes.len() as u32).to_le_bytes());
        directory.extend(name.as_bytes());
        bytes.extend(b"PK\x03\x04");
        bytes.extend(&shared);
        bytes.extend(name.as_bytes());
        bytes.extend(content);
    }
    let count = (files.len() as u16).to_le_bytes();
    let at = (bytes.len() as u32).to_le_bytes();
    let length = (directory.len() as u32).to_le_bytes();
    bytes.extend(directory);
    bytes.extend(b"PK\x05\x06\0\0\0\0");
    bytes.extend([count, count].concat());
    bytes.extend([length, at].concat());
    bytes.extend([0, 0]);
    bytes
}

/// The names and texts of the files in the zip file `bytes`, by its directory.
pub fn entries(bytes: &[u8]) -> Vec<(String, String)> {
    let short = |at: usize| usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let long = |at: usize| short(at) + (short(at + 2) << 16);
    let end = bytes.windows(4).rposition(|four| four == b"PK\x05\x06");
    let end = end.expect("an end of the directory");
    let mut at = long(end + 16);
    let mut found = Vec::new();
    for _ in 0..short(end + 10) {
        assert_eq!(&bytes[at..at + 4], b"PK\x01\x02");
        let (method, packed, size) = (short(at + 10), long(at + 20), long(at + 24));
        let (name, local) = (short(at + 28), long(at + 42));
        let text = String::from_utf8(bytes[at + 46..at + 46 + name].to_vec()).unwrap();
        at += 46 + name + short(at + 30) + short(at + 32);
        let from = local + 30 + short(local + 26) + short(local + 28);
        let data = &bytes[from..from + packed];
        let mut content = Vec::new();
        match method {
            0 => content.extend(data),
            8 => _ = DeflateDecoder::new(data).read_to_end(&mut content).unwrap(),
            other => panic!("method {other}"),
        }
        assert_eq!(content.len(), size, "{text}");
        found.push((text, String::from_utf8(content).unwrap()));
    }
    found
}
