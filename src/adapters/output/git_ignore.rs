//! The global git ignore file, where a trusted Workspace's local settings file is listed so that
//! git leaves it out, as the comparator lists its own (ADR 0004, ADR 0005).

use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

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
    let existing = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let Some(text) = with_rule(&existing) else {
        return Ok(());
    };
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(file, text)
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

/// The file's text with the rule and LF appended, after a LF if the text lacks a final one.
/// `None` when a line already holds the rule.
fn with_rule(existing: &str) -> Option<String> {
    if existing.lines().any(|line| line == LOCAL_SETTINGS_RULE) {
        return None;
    }
    let mut text = existing.to_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(LOCAL_SETTINGS_RULE);
    text.push('\n');
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file_holds_the_rule_and_lf() {
        assert_eq!(
            with_rule("").as_deref(),
            Some("**/.ryuzi/settings.local.json\n")
        );
    }

    #[test]
    fn the_rule_is_appended_once() {
        assert_eq!(
            with_rule("*.log").as_deref(),
            Some("*.log\n**/.ryuzi/settings.local.json\n")
        );
        assert_eq!(
            with_rule("*.log\r\n**/.ryuzi/settings.local.json\r\n"),
            None
        );
        assert_eq!(with_rule("**/.ryuzi/settings.local.json"), None);
    }
}
