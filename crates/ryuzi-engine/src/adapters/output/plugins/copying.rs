//! The copy of a plugin's folder: what goes into it, and what a link in the folder becomes
//! (fixtures/extensions/plugin-install-edges-print.json, command-links, command-git,
//! command-holds-cache and folder-links*).

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{absolute, Component, Path, PathBuf};

/// A plugin's folder that is copied. Every path in it has its links followed.
pub(super) struct Folder {
    root: PathBuf,
    /// The folder that nothing in the copy may come from outside of.
    bound: PathBuf,
    /// Where the copy goes: what holds that is not copied into it.
    place: PathBuf,
}

/// What the copy has in place of a link.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Link {
    /// The link leads to something of the folder: a link by this path to the same of the copy.
    Within(PathBuf),
    /// It leads to something else in the bound: a copy of what is at this path.
    Beside(PathBuf),
    /// It leads out, or to nothing: nothing.
    Out,
}

impl Folder {
    /// The folder `root`, whose links may not lead out of `bound`, for a copy that goes below
    /// `place`.
    pub fn new(root: &Path, bound: &Path, place: &Path) -> io::Result<Folder> {
        Ok(Folder {
            root: fs::canonicalize(root)?,
            bound: fs::canonicalize(bound)?,
            place: followed(&absolute(place)?),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether the copy goes without the entry `name` of `folder`: the repository of the plugin's
    /// folder, and what the copy goes into.
    pub fn leaves_out(&self, folder: &Path, name: &OsStr) -> bool {
        let holds_the_copy = || {
            let below = self.place.strip_prefix(&self.root).ok();
            below.and_then(|below| below.iter().next()) == Some(name)
        };
        folder == self.root && (name == ".git" || holds_the_copy())
    }

    /// What the copy has in place of `link`.
    pub fn link(&self, link: &Path) -> Link {
        let folder = link.parent().map(fs::canonicalize);
        let (Ok(target), Some(Ok(folder))) = (fs::canonicalize(link), folder) else {
            return Link::Out;
        };
        if !target.starts_with(&self.root) {
            return match target.starts_with(&self.bound) {
                true => Link::Beside(target),
                false => Link::Out,
            };
        }
        let parts = folder.components().zip(target.components());
        let shared = parts.take_while(|(one, other)| one == other).count();
        let up = folder.components().skip(shared);
        let path: PathBuf = up
            .map(|_| Component::ParentDir)
            .chain(target.components().skip(shared))
            .collect();
        Link::Within(match path.as_os_str().is_empty() {
            true => Component::CurDir.as_os_str().into(),
            false => path,
        })
    }

    /// Copies the folder to `to`.
    pub fn copy(&self, to: &Path) -> io::Result<()> {
        self.copy_all(to, &mut Vec::new())
    }

    /// `copying` holds the folders being copied: a link to one of them, which would copy without
    /// end, ends the copy.
    fn copy_all(&self, to: &Path, copying: &mut Vec<PathBuf>) -> io::Result<()> {
        if copying.contains(&self.root) {
            let folder = self.root.display();
            return Err(io::Error::other(format!(
                "a link leads to {folder}, a folder it is in"
            )));
        }
        copying.push(self.root.clone());
        self.copy_folder(&self.root, to, copying)?;
        copying.pop();
        Ok(())
    }

    fn copy_folder(&self, from: &Path, to: &Path, copying: &mut Vec<PathBuf>) -> io::Result<()> {
        // Read before the copy begins, which can be made beside what is copied.
        let entries = fs::read_dir(from)?.collect::<io::Result<Vec<_>>>()?;
        fs::create_dir_all(to)?;
        for entry in entries {
            let (source, name) = (entry.path(), entry.file_name());
            if self.leaves_out(from, &name) {
                continue;
            }
            let target = to.join(name);
            let kind = entry.file_type()?;
            if kind.is_dir() {
                self.copy_folder(&source, &target, copying)?;
            } else if kind.is_file() {
                fs::copy(&source, &target)?;
            } else if kind.is_symlink() {
                let leads_to = match self.link(&source) {
                    Link::Within(path) => match make_link(&path, source.is_dir(), &target) {
                        Ok(()) => continue,
                        // Windows lets not every user make one.
                        Err(_) => fs::canonicalize(&source)?,
                    },
                    Link::Beside(path) => path,
                    Link::Out => continue,
                };
                if !leads_to.is_dir() {
                    fs::copy(&leads_to, &target)?;
                    continue;
                }
                let beside = Folder {
                    root: leads_to,
                    bound: self.bound.clone(),
                    place: self.place.clone(),
                };
                beside.copy_all(&target, copying)?;
            }
        }
        Ok(())
    }
}

/// `path` with the links in what is there of it followed.
fn followed(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => followed(parent).join(name),
        _ => path.to_path_buf(),
    })
}

/// Makes `at` a link by the relative path `to`, which leads to a folder when `folder`.
#[cfg(windows)]
fn make_link(to: &Path, folder: bool, at: &Path) -> io::Result<()> {
    match folder {
        true => std::os::windows::fs::symlink_dir(to, at),
        false => std::os::windows::fs::symlink_file(to, at),
    }
}

#[cfg(not(windows))]
fn make_link(to: &Path, _folder: bool, at: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    /// Makes `link` a link to the folder `target`: a junction on Windows, which needs no
    /// privilege, and a symbolic link elsewhere.
    fn link_folder(target: &Path, link: &Path) {
        // In one spelling: `mklink` takes a slash for the start of an option.
        #[cfg(windows)]
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([link, target].map(|path| path.components().collect::<PathBuf>()))
            .output()
            .is_ok_and(|output| output.status.success());
        #[cfg(not(windows))]
        let made = std::os::unix::fs::symlink(target, link).is_ok();
        assert!(made, "no link at {}", link.display());
    }

    /// A marketplace with a plugin, a folder beside the plugin, and a folder outside.
    fn seeded(scratch: &Scratch) -> (PathBuf, PathBuf) {
        let market = scratch.0.join("market");
        for (file, text) in [
            ("market/plugin/inner/a.md", "a"),
            ("market/beside/b.md", "b"),
            ("outside/c.md", "c"),
        ] {
            let file = scratch.0.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let plugin = market.join("plugin");
        (market, plugin)
    }

    #[test]
    fn a_link_leads_to_the_same_in_the_copy_or_to_what_is_in_the_bound() {
        let scratch = Scratch::new("copy-links");
        let (market, plugin) = seeded(&scratch);
        fs::create_dir_all(plugin.join("deep/er")).unwrap();
        for (target, link) in [
            ("market/plugin/inner", "same"),
            ("market/plugin/inner", "deep/er/same"),
            ("market/beside", "beside"),
            ("outside", "out"),
        ] {
            link_folder(&scratch.0.join(target), &plugin.join(link));
        }
        let place = scratch.0.join("cache/m/p");
        let folder = Folder::new(&plugin, &market, &place).unwrap();
        let link = |name: &str| folder.link(&plugin.join(name));
        assert_eq!(link("same"), Link::Within("inner".into()));
        let deep = Path::new("..").join("..").join("inner");
        assert_eq!(link("deep/er/same"), Link::Within(deep));
        assert_eq!(link("out"), Link::Out);
        assert!(matches!(link("beside"), Link::Beside(path) if path.ends_with("market/beside")));
        let to = place.join("1.0.0");
        folder.copy(&to).unwrap();
        let read = |name: &str| fs::read_to_string(to.join(name)).ok();
        assert_eq!(read("same/a.md").as_deref(), Some("a"));
        assert_eq!(read("deep/er/same/a.md").as_deref(), Some("a"));
        assert_eq!(read("beside/b.md").as_deref(), Some("b"));
        assert!(fs::symlink_metadata(to.join("out")).is_err());
        // Bound by itself, it has nothing of what is beside it.
        let alone = Folder::new(&plugin, &plugin, &place).unwrap();
        assert_eq!(alone.link(&plugin.join("beside")), Link::Out);
    }

    #[test]
    fn a_link_to_a_folder_being_copied_ends_the_copy() {
        let scratch = Scratch::new("copy-cycle");
        let (market, plugin) = seeded(&scratch);
        link_folder(&market.join("beside"), &plugin.join("beside"));
        link_folder(&plugin, &market.join("beside/back"));
        let to = scratch.0.join("copy");
        let folder = Folder::new(&plugin, &market, &to).unwrap();
        let error = folder.copy(&to).unwrap_err().to_string();
        assert!(error.ends_with("a folder it is in"), "{error}");
    }

    #[test]
    fn a_copy_does_not_hold_itself() {
        let scratch = Scratch::new("copy-itself");
        let (market, _) = seeded(&scratch);
        let place = market.join("cache/m/p");
        let to = place.join("1.0.0");
        Folder::new(&market, &market, &place)
            .and_then(|folder| folder.copy(&to))
            .unwrap();
        assert!(to.join("plugin/inner/a.md").is_file());
        assert!(!to.join("cache").exists());
    }
}
