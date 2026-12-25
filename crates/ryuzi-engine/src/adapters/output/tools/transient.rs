//! Bash output of a print run without Session persistence. A resumed Session can
//! share this directory with a live writer, so never sweep it or remove a tree.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub(super) struct Transient {
    profile: PathBuf,
    files: Vec<Owned>,
    folders: Vec<Owned>,
}

impl Transient {
    pub(super) fn new(profile: PathBuf) -> Self {
        Self {
            profile,
            files: Vec::new(),
            folders: Vec::new(),
        }
    }

    pub(super) fn save(
        &mut self,
        folder: &Path,
        path: &Path,
        mut output: impl Read,
    ) -> io::Result<()> {
        let relative = folder
            .strip_prefix(&self.profile)
            .map_err(io::Error::other)?;
        let mut dir = self.profile.clone();
        self.create_dir(&dir)?;
        for part in relative {
            dir.push(part);
            self.create_dir(&dir)?;
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const GENERIC_WRITE: u32 = 0x40000000;
            options.access_mode(GENERIC_WRITE | DELETE);
        }
        let mut file = options.open(path)?;
        let written = io::copy(&mut output, &mut file);
        // Even a partial write belongs to this run.
        self.files.push(Owned {
            file,
            path: path.to_owned(),
        });
        written.map(|_| ())
    }

    fn create_dir(&mut self, dir: &Path) -> io::Result<()> {
        match fs::create_dir(dir) {
            Ok(()) => self.folders.push(Owned::directory(dir)?),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && dir.is_dir() => {}
            Err(e) => return Err(e),
        }
        Ok(())
    }
}

impl Drop for Transient {
    fn drop(&mut self) {
        for file in self.files.drain(..) {
            file.remove();
        }
        for folder in self.folders.drain(..).rev() {
            folder.remove();
        }
    }
}

/// Hold the object open through cleanup so a replacement cannot reuse its identity.
struct Owned {
    file: File,
    path: PathBuf,
}

#[cfg(windows)]
const DELETE: u32 = 0x10000;

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct FileIdInfo {
    volume_serial_number: u64,
    file_id: [u8; 16],
}

#[cfg(windows)]
pub(super) fn identity(file: &File) -> Option<(u64, [u8; 16])> {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandleEx(
            handle: *mut std::ffi::c_void,
            class: i32,
            info: *mut FileIdInfo,
            size: u32,
        ) -> i32;
    }
    const FILE_ID_INFO: i32 = 18;
    let mut info = FileIdInfo::default();
    // SAFETY: the handle stays open and info has the layout and size of FILE_ID_INFO.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FILE_ID_INFO,
            &mut info,
            size_of::<FileIdInfo>() as u32,
        )
    };
    (ok != 0).then_some((info.volume_serial_number, info.file_id))
}

#[cfg(windows)]
impl Owned {
    fn open_entry(path: &Path, access: u32) -> io::Result<File> {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x02000000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x00200000;
        OpenOptions::new()
            .access_mode(access)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
    }

    fn directory(path: &Path) -> io::Result<Self> {
        Ok(Self {
            file: Self::open_entry(path, DELETE)?,
            path: path.to_owned(),
        })
    }

    /// A handle follows a rename. Only mark it for deletion if the original path
    /// still names its object. Windows refuses a nonempty directory.
    fn remove(self) {
        use std::os::windows::io::AsRawHandle;
        let Ok(entry) = Self::open_entry(&self.path, 0) else {
            return;
        };
        let (Some(original), Some(current)) = (identity(&self.file), identity(&entry)) else {
            return;
        };
        if original != current {
            return;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn SetFileInformationByHandle(
                handle: *mut std::ffi::c_void,
                class: i32,
                info: *const u8,
                size: u32,
            ) -> i32;
        }
        const FILE_DISPOSITION_INFO: i32 = 4;
        // SAFETY: the handle lives through the call and FILE_DISPOSITION_INFO
        // consists of a single BOOLEAN, here TRUE.
        unsafe {
            SetFileInformationByHandle(self.file.as_raw_handle(), FILE_DISPOSITION_INFO, &1, 1);
        }
    }
}

#[cfg(unix)]
impl Owned {
    fn directory(path: &Path) -> io::Result<Self> {
        Ok(Self {
            file: File::open(path)?,
            path: path.to_owned(),
        })
    }

    fn remove(self) {
        use std::os::unix::fs::MetadataExt;
        let (Ok(original), Ok(current)) = (self.file.metadata(), fs::symlink_metadata(&self.path))
        else {
            return;
        };
        if (original.dev(), original.ino()) != (current.dev(), current.ino()) {
            return;
        }
        if original.is_dir() {
            let _ = fs::remove_dir(self.path);
        } else {
            let _ = fs::remove_file(self.path);
        }
    }
}
