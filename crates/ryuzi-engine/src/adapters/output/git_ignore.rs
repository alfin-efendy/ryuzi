//! The global git ignore file, where a trusted Workspace's local settings file is listed so that
//! git leaves it out, as the comparator lists its own (ADR 0004, ADR 0005).

use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use super::profile;

/// The rule for every local settings file (ADR 0004).
const LOCAL_SETTINGS_RULE: &str = "**/.ryuzi/settings.local.json";

/// Adds the local settings rule to the global git ignore file, unless a line already holds it:
/// `git/ignore` under `XDG_CONFIG_HOME`, or else `.config/git/ignore` in the home directory. Git's
/// own `core.excludesfile` is not read.
pub fn ignore_local_settings() -> io::Result<()> {
    let Some(file) = global_file() else {
        return Ok(());
    };
    append_rule(&file)
}

fn append_rule(file: &Path) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(file)?;
    let mut reader = BufReader::new(&file);
    let mut line = Vec::new();
    let mut separator = "";
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let content = match line.strip_suffix(b"\n") {
            Some(text) => text.strip_suffix(b"\r").unwrap_or(text),
            None => {
                separator = "\n";
                &line[..]
            }
        };
        if content == LOCAL_SETTINGS_RULE.as_bytes() {
            return Ok(());
        }
    }
    let suffix = format!("{separator}{LOCAL_SETTINGS_RULE}\n");
    if file.write(suffix.as_bytes())? != suffix.len() {
        return Err(io::ErrorKind::WriteZero.into());
    }
    Ok(())
}

fn global_file() -> Option<PathBuf> {
    match env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty()) {
        Some(config) => Some(PathBuf::from(config).join("git").join("ignore")),
        None => Some(
            profile::home_dir()?
                .join(".config")
                .join("git")
                .join("ignore"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    fn check(name: &str, before: Option<&[u8]>, after: &[u8]) {
        let root = Scratch::new(name);
        let file = root.0.join("git/ignore");
        if let Some(bytes) = before {
            fs::create_dir(file.parent().unwrap()).unwrap();
            fs::write(&file, bytes).unwrap();
        }
        append_rule(&file).unwrap();
        assert_eq!(fs::read(file).unwrap(), after);
    }

    #[test]
    fn creates_missing_ignore_file_and_parent() {
        check("ignore-new", None, b"**/.ryuzi/settings.local.json\n");
    }

    #[test]
    fn adds_a_missing_final_lf_without_decoding_the_old_bytes() {
        check(
            "ignore-lf",
            Some(b"*.log\xff"),
            b"*.log\xff\n**/.ryuzi/settings.local.json\n",
        );
    }

    #[test]
    fn leaves_an_existing_rule_alone() {
        let original = b"*.log\r\n**/.ryuzi/settings.local.json\r\nmore";
        check("ignore-present", Some(original), original);
        check(
            "ignore-end",
            Some(LOCAL_SETTINGS_RULE.as_bytes()),
            LOCAL_SETTINGS_RULE.as_bytes(),
        );
    }

    #[test]
    fn keeps_crlf_lines_intact() {
        check(
            "ignore-crlf",
            Some(b"a\r\nb\r\n"),
            b"a\r\nb\r\n**/.ryuzi/settings.local.json\n",
        );
    }

    #[test]
    fn the_rule_is_appended_once() {
        check(
            "ignore-log",
            Some(b"*.log"),
            b"*.log\n**/.ryuzi/settings.local.json\n",
        );
    }
}
