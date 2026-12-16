//! `ryuzi doctor`: a short fixed diagnosis. No recording of another product's diagnosis output
//! exists, so this report is Ryuzi's own design and nothing is copied.

use std::env;
use std::fs;
use std::io::{self, IsTerminal};
use std::path::PathBuf;

use crate::adapters::output::anthropic::Anthropic;
use crate::adapters::output::antigravity::Antigravity;
use crate::adapters::output::credentials::Protected;
use crate::adapters::output::openai::OpenAi;
use crate::adapters::output::profile;
use crate::adapters::output::settings;
use crate::application::chat::{Access, CredentialStore, Source};
use crate::domain::workspace::ProjectSettings;

#[derive(Clone, Copy)]
enum FileState {
    Valid,
    Missing,
    Invalid,
}

impl FileState {
    fn word(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Missing => "missing",
            Self::Invalid => "invalid",
        }
    }

    fn problem(self) -> bool {
        matches!(self, Self::Invalid)
    }
}

fn file_state(project: ProjectSettings) -> FileState {
    match project {
        ProjectSettings::Absent => FileState::Missing,
        ProjectSettings::Valid { .. } => FileState::Valid,
        ProjectSettings::Invalid(_) => FileState::Invalid,
    }
}

fn read_state(file: Option<PathBuf>) -> FileState {
    let Some(file) = file else {
        return FileState::Missing;
    };
    match fs::read(&file) {
        Ok(bytes) => file_state(settings::parse(file, &bytes)),
        Err(_) => FileState::Missing,
    }
}

fn profile_word() -> &'static str {
    let Some(dir) = profile::data_dir() else {
        return "missing";
    };
    match fs::read_dir(&dir) {
        Ok(_) => "found",
        Err(_) => match fs::symlink_metadata(&dir) {
            Ok(_) => "unreadable",
            Err(error) if error.kind() == io::ErrorKind::NotFound => "missing",
            Err(_) => "unreadable",
        },
    }
}

fn credential_word() -> &'static str {
    let store = Protected::open();
    let mut has_credential = false;
    for provider in [Anthropic::PROVIDER, OpenAi::PROVIDER, Antigravity::ID] {
        match store.load(provider) {
            Ok(Some(_)) => has_credential = true,
            Ok(None) => {}
            Err(_) => return "unreadable",
        }
    }
    match has_credential {
        true => "readable",
        false => "empty",
    }
}

fn provider_source<'a>(access: &'a [Access], id: &str) -> Option<&'a Source> {
    access
        .iter()
        .find(|entry| entry.id == id)
        .and_then(|entry| entry.source.as_ref().ok()?.as_ref())
}

fn access_word(source: Option<&Source>) -> &'static str {
    match source {
        Some(Source::OAuth(..)) => "signed in (subscription)",
        Some(Source::Saved) => "signed in (API key)",
        Some(Source::Environment(_)) => "key from the environment",
        None => "not signed in",
    }
}

fn antigravity_word(source: Option<&Source>) -> &'static str {
    match source {
        Some(Source::OAuth(..)) => "signed in (subscription)",
        _ => "not signed in",
    }
}

/// The report text and exit status: 0 when every check is fine, 1 when one found a problem.
pub fn report() -> (String, u8) {
    let workspace = env::current_dir().unwrap_or_default();
    let trusted = crate::workspace_trusted();
    let profile = profile_word();
    let mut problems = 0u32;
    if profile != "found" {
        problems += 1;
    }

    let user = read_state(settings::user_settings_file());
    if user.problem() {
        problems += 1;
    }

    let (project, local) = if trusted {
        let project = file_state(settings::project_settings(&workspace));
        let local = read_state(Some(workspace.join(settings::LOCAL_FILE)));
        if project.problem() {
            problems += 1;
        }
        if local.problem() {
            problems += 1;
        }
        (project.word(), local.word())
    } else {
        (
            "skipped (workspace not trusted)",
            "skipped (workspace not trusted)",
        )
    };

    let credential = credential_word();
    if credential == "unreadable" {
        problems += 1;
    }

    let version = super::version(false);
    let version = version.trim_end();
    let version = version.strip_suffix(" (Ryuzi)").unwrap_or(version);
    let access = crate::access_chat().access();
    let anthropic = access_word(provider_source(&access, Anthropic::PROVIDER));
    let openai = access_word(provider_source(&access, OpenAi::PROVIDER));
    let antigravity = antigravity_word(provider_source(&access, Antigravity::ID));
    let terminal = if io::stdin().is_terminal() && io::stdout().is_terminal() {
        "interactive"
    } else {
        "not a terminal"
    };
    let result = match problems {
        0 => "no problems found".to_owned(),
        count => format!("{count} problems found"),
    };

    let lines = [
        format!("Ryuzi {version}"),
        format!("Profile folder: {profile}"),
        format!("User settings: {}", user.word()),
        format!("Project settings: {project}"),
        format!("Local project settings: {local}"),
        format!("Credential store: {credential}"),
        format!("Anthropic: {anthropic}"),
        format!("OpenAI: {openai}"),
        format!("Antigravity: {antigravity}"),
        "OpenCode Free: public access".to_owned(),
        format!("Terminal: {terminal}"),
        format!("Result: {result}"),
    ];
    let mut text = lines.join("\n");
    text.push('\n');
    let status = if problems == 0 { 0 } else { 1 };
    (text, status)
}
