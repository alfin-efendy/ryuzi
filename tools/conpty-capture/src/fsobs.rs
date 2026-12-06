//! Recursive directory listings and their differences.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

use serde_json::{json, Value};

#[derive(Clone, PartialEq, Eq)]
pub struct Entry {
    pub dir: bool,
    pub size: u64,
    pub hash: u64,
}

const HASH_LIMIT: u64 = 16 * 1024 * 1024;

fn fnv1a(path: &Path, size: u64) -> u64 {
    if size > HASH_LIMIT {
        return size;
    }
    let mut hash = 0xcbf29ce484222325u64;
    let Ok(mut file) = fs::File::open(path) else {
        return 0;
    };
    let mut buf = [0u8; 65536];
    while let Ok(n) = file.read(&mut buf) {
        if n == 0 {
            break;
        }
        for b in &buf[..n] {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

pub fn scan(root: &Path) -> BTreeMap<String, Entry> {
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Entry>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            out.insert(
                rel,
                Entry {
                    dir: true,
                    size: 0,
                    hash: 0,
                },
            );
            walk(root, &path, out);
        } else {
            let size = meta.len();
            out.insert(
                rel,
                Entry {
                    dir: false,
                    size,
                    hash: fnv1a(&path, size),
                },
            );
        }
    }
}

pub fn diff(before: &BTreeMap<String, Entry>, after: &BTreeMap<String, Entry>) -> Vec<Value> {
    let mut changes = Vec::new();
    for (path, entry) in after {
        let kind = if entry.dir { "dir" } else { "file" };
        match before.get(path) {
            None => changes
                .push(json!({ "change": "added", "path": path, "kind": kind, "size": entry.size })),
            Some(old) if old != entry => changes.push(
                json!({ "change": "modified", "path": path, "kind": kind, "size": entry.size }),
            ),
            _ => {}
        }
    }
    for (path, entry) in before {
        if !after.contains_key(path) {
            let kind = if entry.dir { "dir" } else { "file" };
            changes.push(json!({ "change": "removed", "path": path, "kind": kind }));
        }
    }
    changes
}
