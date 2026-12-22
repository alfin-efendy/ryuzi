//! A workflow run's records on disk (F12 R66; ticket 47): the Session's folder in Ryuzi's
//! profile, and each agent's conversation in a journal of its own, as a Session's is written.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::adapters::output::journal::{Entrypoint, Writer};
use crate::adapters::output::process;
use crate::application::session::Journal;
use crate::application::tools::workflow::records::Records;

/// Writes a run's records into the folders their paths name.
pub struct Disk;

impl Records for Disk {
    fn append(&self, path: &Path, line: &str) -> Result<(), String> {
        folder(path)?;
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .map_err(|error| error.to_string())?;
        file.write_all(format!("{line}\n").as_bytes())
            .map_err(|error| error.to_string())
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        folder(path)?;
        fs::write(path, text).map_err(|error| error.to_string())
    }

    fn conversation(&self, path: PathBuf, cwd: &Path) -> Box<dyn Journal> {
        Box::new(Writer::create(path, cwd, Entrypoint::Print))
    }

    fn time(&self, ms: u64) -> String {
        process::iso_time(ms)
    }
}

/// Makes the folder of the file at `path`.
fn folder(path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("the file has no folder")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())
}
