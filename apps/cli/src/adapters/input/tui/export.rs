//! The local file paths and dialogs of /export (fixtures/sessions/export-dialog-and-paths-120x40.json).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf, Prefix};

use super::draft::Draft;
use super::keys::{Input, Key};
use super::view::{self, Entry};
use super::wrap;
use crate::adapters::output::{files, history, process, profile};
use crate::application::chat::CredentialMask;
use crate::domain::permission::Places;

pub const EXISTS: &str =
    "Couldn't export conversation: the file already exists · run /export to overwrite it";

pub struct Dialog {
    pub line: String,
    stage: Stage,
    filename: Draft,
    focus: usize,
}

enum Stage {
    Destination,
    Filename,
    Overwrite(PathBuf),
}

pub enum Choice {
    Clipboard,
    Save { path: PathBuf, overwrite: bool },
    Result(String),
}

impl Dialog {
    pub(super) fn dismissal(&self) -> Option<super::cancellation::Dismiss> {
        use super::cancellation::Dismiss::*;
        match self.stage {
            Stage::Destination => Some(Cancel),
            Stage::Overwrite(_) => Some(Back),
            Stage::Filename => None,
        }
    }

    pub fn new(line: String, transcript: &[Entry], mask: &CredentialMask) -> Self {
        let stem = transcript
            .iter()
            .find_map(|entry| match entry {
                Entry::Submitted { line, .. } if !line.starts_with('/') => Some(line.as_str()),
                Entry::SlashPrompt { line, .. } => Some(line.as_str()),
                _ => None,
            })
            .map(|text| view::export_text(text, mask))
            .unwrap_or_default();
        let sanitized: String = stem
            .chars()
            .take(if stem.chars().count() > 50 { 49 } else { 50 })
            .map(|ch| ch.to_ascii_lowercase())
            .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || ch.is_whitespace())
            .collect();
        let slug = sanitized
            .split(|ch: char| ch == '-' || ch.is_whitespace())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let stamp = process::local_file_stamp();
        let filename = if slug.is_empty() {
            format!("conversation-{stamp}.txt")
        } else {
            format!("{stamp}-{slug}.txt")
        };
        let mut draft = Draft::default();
        draft.set(&filename, true);
        Self {
            line,
            stage: Stage::Destination,
            filename: draft,
            focus: 0,
        }
    }

    pub fn input(&mut self, input: Input, workspace: &Path) -> Option<Choice> {
        let key = match input {
            Input::Key(key) => key,
            Input::Paste(text) => {
                if matches!(self.stage, Stage::Filename) {
                    self.filename.insert(&text.replace(['\r', '\n'], ""));
                }
                return None;
            }
        };
        if key == Key::Esc {
            self.focus = 0;
            self.stage = match self.stage {
                Stage::Destination => return Some(Choice::Result("Export cancelled".into())),
                Stage::Filename => Stage::Destination,
                Stage::Overwrite(_) => Stage::Filename,
            };
            return None;
        }
        match (&self.stage, key) {
            (Stage::Destination | Stage::Overwrite(_), Key::Up | Key::Down) => {
                self.focus = 1 - self.focus;
            }
            (Stage::Destination, Key::Enter) if self.focus == 0 => {
                return Some(Choice::Clipboard);
            }
            (Stage::Destination, Key::Enter) => self.stage = Stage::Filename,
            (Stage::Filename, Key::Enter) if !self.filename.text().trim().is_empty() => {
                match path(workspace, self.filename.text().trim()) {
                    Ok(path) if path.symlink_metadata().is_ok() => self.overwrite(path),
                    Ok(path) => {
                        return Some(Choice::Save {
                            path,
                            overwrite: false,
                        })
                    }
                    Err(error) => return Some(Choice::Result(failed(&error))),
                }
            }
            (Stage::Filename, Key::Char(ch)) if !ch.is_control() => {
                self.filename.insert(&ch.to_string());
            }
            (Stage::Filename, Key::Backspace) => self.filename.backspace(),
            (Stage::Filename, Key::Delete) => self.filename.delete(),
            (Stage::Filename, Key::Left) => self.filename.left(),
            (Stage::Filename, Key::Right) => self.filename.right(),
            (Stage::Filename, Key::Home) => self.filename.home(usize::MAX),
            (Stage::Filename, Key::End) => self.filename.end(usize::MAX),
            (Stage::Overwrite(_), Key::Enter) if self.focus == 0 => self.stage = Stage::Filename,
            (Stage::Overwrite(path), Key::Enter) => {
                return Some(Choice::Save {
                    path: path.clone(),
                    overwrite: true,
                });
            }
            _ => {}
        }
        None
    }

    /// The no-overwrite write can also discover a file that appeared after the name was entered.
    pub fn overwrite(&mut self, path: PathBuf) {
        self.focus = 0;
        self.stage = Stage::Overwrite(path);
    }

    pub fn rows(&self, width: usize) -> (Vec<String>, Option<(usize, usize)>) {
        let choice = |i, text| {
            let mark = if self.focus == i { '❯' } else { ' ' };
            format!("  {mark} {text}")
        };
        let rule = "▔".repeat(width);
        let title = "  Export conversation".into();
        let mut cursor = None;
        let rows = match &self.stage {
            Stage::Destination => vec![
                rule,
                title,
                String::new(),
                choice(
                    0,
                    "Copy to clipboard  Copy the conversation to your system clipboard",
                ),
                choice(
                    1,
                    "Save to file       Save the conversation to a file in the current directory",
                ),
                String::new(),
                "  ↑/↓ to navigate · Enter to select · Esc to cancel".into(),
            ],
            Stage::Filename => {
                let name = self.filename.text();
                let before: String = self.filename.chars()[..self.filename.cursor()]
                    .iter()
                    .collect();
                cursor = Some((4, (4 + wrap::cells(&before)).min(width.saturating_sub(1))));
                vec![
                    rule,
                    title,
                    String::new(),
                    "  File name".into(),
                    format!("  > {name}"),
                    String::new(),
                    "  Enter to save · Esc to go back".into(),
                ]
            }
            Stage::Overwrite(path) => vec![
                rule,
                "  Overwrite this file?".into(),
                String::new(),
                "  A file with this name is already there.".into(),
                format!(
                    "  {}",
                    view::export_text(&path.display().to_string(), &CredentialMask::default())
                ),
                String::new(),
                choice(0, "No, change the name"),
                choice(1, "Yes, overwrite"),
                String::new(),
                "  Enter to confirm · Esc to go back".into(),
            ],
        };
        (rows, cursor)
    }
}

/// Resolve the chosen file while keeping the caller's path spelling for the transcript.
pub fn path(workspace: &Path, filename: &str) -> io::Result<PathBuf> {
    let places = Places {
        working: vec![workspace.to_owned()],
        home: None,
    };
    let mut path = places.resolve(Path::new(filename));
    if !path.is_absolute()
        || path.file_name().is_none()
        || path.components().any(|part| match part {
            Component::Prefix(prefix) => !matches!(prefix.kind(), Prefix::Disk(_)),
            Component::Normal(name) => cfg!(windows) && name.to_string_lossy().contains(':'),
            _ => false,
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "choose a local file name",
        ));
    }
    if path.extension().is_none() {
        path.set_extension("txt");
    }
    Ok(path)
}

pub fn failed(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::AlreadyExists => EXISTS.into(),
        _ => format!("Couldn't export conversation: {error}"),
    }
}

/// Publish the complete export, refusing an existing destination unless the dialog confirmed it.
pub fn save(path: &Path, content: &str, overwrite: bool) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    // An explicitly named new text export cannot replace profile state.
    let new_text = !overwrite
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"));
    if !new_text
        && profile::data_dir().is_some_and(|data| {
            let root = std::path::absolute(&data).unwrap_or(data);
            let places = Places {
                working: vec![root.clone()],
                home: None,
            };
            if places.holding(path).is_some() {
                return true;
            }
            let Ok(root) = root.canonicalize() else {
                return false;
            };
            let places = Places {
                working: vec![root],
                home: None,
            };
            parent
                .ancestors()
                .find_map(|directory| directory.canonicalize().ok())
                .is_some_and(|directory| places.holding(&directory).is_some())
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "choose a file outside Ryuzi's profile",
        ));
    }
    if overwrite {
        let metadata = path.symlink_metadata()?;
        if !metadata.file_type().is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the destination is not a regular file",
            ));
        }
    }
    fs::create_dir_all(parent)?;
    let stage = parent.join(format!(".{}.ryuzi-export", history::new_session_id()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const GENERIC_WRITE: u32 = 0x40000000;
        const DELETE: u32 = 0x10000;
        const FILE_SHARE_DELETE: u32 = 4;
        // Reserve delete access through publication and cleanup. A reader that
        // denies deletion cannot grab the stage between closing and renaming it.
        options
            .access_mode(GENERIC_WRITE | DELETE)
            .share_mode(FILE_SHARE_DELETE);
    }
    let mut file = options.open(&stage)?;
    let written = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all());
    #[cfg(not(windows))]
    drop(file);
    let published = written.and_then(|()| {
        if overwrite {
            retry_busy_rename(|| fs::rename(&stage, path))
        } else {
            files::publish_new(&stage, path)
        }
    });
    if overwrite && published.is_ok() {
        return Ok(());
    }
    match fs::remove_file(&stage) {
        Ok(()) => published,
        // The no-link fallback also consumes the stage on success.
        Err(error) if error.kind() == io::ErrorKind::NotFound => published,
        Err(error) => Err(error),
    }
}

// Windows refuses to replace a destination opened without FILE_SHARE_DELETE.
// Give a short-lived reader time to close, keeping the original intact throughout.
fn retry_busy_rename(mut rename: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    #[cfg(windows)]
    for ms in [2, 4, 8, 16, 32, 64, 128] {
        const ERROR_ACCESS_DENIED: i32 = 5;
        const ERROR_SHARING_VIOLATION: i32 = 32;
        let Err(error) = rename() else {
            return Ok(());
        };
        if !matches!(
            error.raw_os_error(),
            Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION)
        ) {
            return Err(error);
        }
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    rename()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    #[cfg(windows)]
    fn hold_for_reading(path: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        const FILE_SHARE_WRITE: u32 = 2;
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(path)
            .unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn overwrite_completes_when_a_reader_releases_the_destination() {
        let scratch = Scratch::new("export-brief-reader");
        let path = scratch.0.join("up.txt");
        let stage = scratch.0.join("stage");
        save(&path, "first", false).unwrap();
        fs::write(&stage, "second").unwrap();
        let mut reader = Some(hold_for_reading(&path));
        retry_busy_rename(|| {
            let result = fs::rename(&stage, &path);
            // Release only after Windows has refused the first rename.
            if reader.take().is_some() {
                assert_eq!(result.as_ref().unwrap_err().raw_os_error(), Some(5));
                assert_eq!(fs::read_to_string(&path).unwrap(), "first");
            }
            result
        })
        .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second");
        assert!(!stage.exists());
    }

    #[cfg(windows)]
    #[test]
    fn refused_overwrite_preserves_the_original_and_removes_the_stage() {
        let scratch = Scratch::new("export-held-reader");
        let path = scratch.0.join("up.txt");
        save(&path, "first", false).unwrap();
        let _reader = hold_for_reading(&path);
        let error = save(&path, "second", true).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(5));
        assert_eq!(fs::read_to_string(&path).unwrap(), "first");
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
    }

    #[test]
    fn explicit_paths_resolve_and_keep_create_only_semantics() {
        let scratch = Scratch::new("export-explicit-path");
        let workspace = scratch.0.join("workspace");
        assert_eq!(
            path(&workspace, "conv").unwrap(),
            workspace.join("conv.txt")
        );
        let file = path(&workspace, "sub/conv.md").unwrap();
        assert_eq!(file, workspace.join("sub").join("conv.md"));
        save(&file, "subfolder content", false).unwrap();
        let up = path(&workspace, "../up.txt").unwrap();
        assert_eq!(up, scratch.0.join("up.txt"));
        let absolute = path(&workspace, up.to_str().unwrap()).unwrap();
        assert_eq!(absolute, up);
        save(&absolute, "first", false).unwrap();
        #[cfg(windows)]
        let duplicate = path(&workspace, r"..\up.txt").unwrap();
        #[cfg(not(windows))]
        let duplicate = up.clone();
        assert_eq!(
            save(&duplicate, "duplicate", false).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&up).unwrap(), "first");
        save(&up, "replaced", true).unwrap();
        assert_eq!(fs::read_to_string(&up).unwrap(), "replaced");
        assert_eq!(
            save(&workspace, "directory", true).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
