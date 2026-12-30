//! The document tree under `docs/specs/`.

use std::fs;
use std::path::{Path, PathBuf};

pub struct Family {
    /// `docs/specs/<date>-<spec_id>`, with forward slashes.
    pub rel: String,
    pub spec_id: String,
    pub dir: PathBuf,
}

/// The spec id of a folder named `<YYYY-MM-DD>-<spec_id>`.
pub fn spec_id(folder: &str) -> Option<&str> {
    let b = folder.as_bytes();
    if b.len() > 11 && b[4] == b'-' && b[7] == b'-' && b[10] == b'-' {
        Some(&folder[11..])
    } else {
        None
    }
}

fn is_family(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() > 4 && b[0] == b'f' && b[1].is_ascii_digit() && b[2].is_ascii_digit() && b[3] == b'-'
}

fn folders(root: &Path) -> Vec<(String, String, PathBuf)> {
    let specs = root.join("docs/specs");
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&specs) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !e.path().is_dir() {
                continue;
            }
            if let Some(id) = spec_id(&name) {
                out.push((name.clone(), id.to_string(), e.path()));
            }
        }
    }
    out.sort_by(|a, b| (&a.1, &a.0).cmp(&(&b.1, &b.0)));
    out
}

/// The family folders (F01 to F15), in family order.
pub fn families(root: &Path) -> Vec<Family> {
    folders(root)
        .into_iter()
        .filter(|(_, id, _)| is_family(id))
        .map(|(name, id, dir)| Family {
            rel: format!("docs/specs/{name}"),
            spec_id: id,
            dir,
        })
        .collect()
}

/// The root spec's folder, where `index.md` lives.
pub fn root_folder(root: &Path) -> Option<Family> {
    folders(root)
        .into_iter()
        .find(|(_, id, _)| id == "product-parity")
        .map(|(name, id, dir)| Family {
            rel: format!("docs/specs/{name}"),
            spec_id: id,
            dir,
        })
}

pub fn read(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.replace("\r\n", "\n"))
}

/// The ticket file `<NN>-*.md` of a family's ticket set.
pub fn ticket_file(family: &Family, nn: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(family.dir.join("tickets")).ok()?;
    let prefix = format!("{nn}-");
    let mut names: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".md"))
        })
        .collect();
    names.sort();
    names.into_iter().next()
}

pub fn ticket_files(family: &Family) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(family.dir.join("tickets"))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| ticket_number(p).is_some())
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|p| ticket_number(p));
    v
}

/// The number of a ticket file `<NN>-*.md` or `<NNN>-*.md`.
fn ticket_number(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_str()?;
    let (digits, rest) = name.split_once('-')?;
    let numbered = (2..=3).contains(&digits.len()) && digits.bytes().all(|c| c.is_ascii_digit());
    (numbered && rest.ends_with(".md"))
        .then(|| digits.parse().ok())
        .flatten()
}

pub fn adr_exists(root: &Path, number: &str) -> bool {
    let prefix = format!("{number}-");
    fs::read_dir(root.join("docs/adr"))
        .map(|rd| {
            rd.flatten().any(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".md"))
            })
        })
        .unwrap_or(false)
}
