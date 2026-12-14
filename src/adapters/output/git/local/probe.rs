//! Process observations for jA. The reference is the Windows build. Its
//! launcher cache (zfl) is cold at startup and its sandbox overlay (Byr,
//! registered by rWd) returns null on Windows.

use std::env;
use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::{instructions, settings, Probe, Process};

pub(super) fn observe(working: &Path) -> Option<Probe> {
    let path = env::var_os("PATH").unwrap_or_default();
    let (folders, mut missed) = search_path(&path);
    let names = programs(&mut missed);
    let executable = lookup(working, &folders, &names, &mut missed);
    let mut git = Probe {
        executable,
        may_have_missed: cfg!(windows) && missed,
        // mOe is a constant false in chunk-y4qb688d.
        doubtful: false,
        ..Probe::default()
    };
    let clean_path = env::join_paths(&folders).ok()?;
    if let Some(program) = &git.executable {
        if !git.doubtful {
            git.process = run(program, working, &clean_path);
        }
    } else if git.may_have_missed {
        return Some(git);
    }
    // A only calls Bun.which for programs registered in B8. In the
    // reference build U disables that registry on Windows (chunk-ba84zmh4).
    // Elsewhere use the ordinary PATH result only to veto, never to run.
    if !cfg!(windows) && git.primary_answer().is_none() {
        git.alternate = folders
            .iter()
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .find(|path| path.is_file());
    }
    Some(git)
}

pub(super) fn remote(path: &Path) -> bool {
    let text = path.to_string_lossy();
    text.starts_with(r"\\") || text.starts_with("//") || text.starts_with(r"\??\")
}

// QOs/DLc (chunk-wydxm13n). An empty, ambiguous or incomplete Windows
// search is different from searching a normal directory that lacks Git.
fn search_path(path: &OsStr) -> (Vec<PathBuf>, bool) {
    let mut missed = false;
    if cfg!(windows) {
        let mut quoted = false;
        for c in path.to_string_lossy().chars() {
            if c == '"' {
                quoted = !quoted;
            } else if quoted && c == ';' {
                missed = true;
            }
        }
    }
    let mut dirs = Vec::new();
    for dir in env::split_paths(path) {
        #[cfg(windows)]
        let dir = PathBuf::from(dir.to_string_lossy().trim());
        if dir.is_absolute() && !remote(&dir) {
            dirs.push(instructions::normalize(&dir));
        } else if dir.has_root()
            || dir.to_string_lossy().contains(':')
            || dir
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        {
            missed = true;
        }
    }
    missed |= dirs.is_empty();
    (dirs, missed)
}

#[cfg(windows)]
fn programs(missed: &mut bool) -> Vec<String> {
    let extensions = env::var("PATHEXT").unwrap_or_else(|_| ".com;.exe;.bat;.cmd".into());
    let mut names = Vec::new();
    for ext in extensions.split(';') {
        let ext = ext.trim().to_ascii_lowercase();
        if matches!(ext.as_str(), ".com" | ".exe" | ".bat" | ".cmd") {
            let name = format!("git{ext}");
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    *missed |= names.len() < 4;
    names
}

#[cfg(not(windows))]
fn programs(_: &mut bool) -> Vec<String> {
    vec!["git".into()]
}

fn inside(root: &Path, path: &Path) -> bool {
    #[cfg(windows)]
    {
        let root = root.to_string_lossy().to_lowercase();
        let path = path.to_string_lossy().to_lowercase();
        Path::new(&path).starts_with(root)
    }
    #[cfg(not(windows))]
    path.starts_with(root)
}

// xz/tBi/E7t. Check both spellings before accepting a PATH entry. An
// executable found only in the working directory is never started.
fn lookup(
    working: &Path,
    folders: &[PathBuf],
    names: &[String],
    missed: &mut bool,
) -> Option<PathBuf> {
    let root = working.canonicalize().ok();
    let cwd = cfg!(windows).then_some(working);
    for dir in cwd.into_iter().chain(folders.iter().map(PathBuf::as_path)) {
        for name in names {
            let candidate = dir.join(name);
            match candidate.symlink_metadata() {
                Ok(meta) if meta.is_file() || meta.is_symlink() => {}
                Ok(_) => continue,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => {
                    *missed = true;
                    continue;
                }
            }
            let Ok(real) = candidate.canonicalize() else {
                *missed = true;
                continue;
            };
            if inside(working, &candidate) || root.as_ref().is_none_or(|root| inside(root, &real)) {
                *missed = true;
                continue;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if !real
                    .metadata()
                    .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
                {
                    continue;
                }
            }
            return Some(candidate);
        }
    }
    None
}

// _S and $r (chunk-wtg44rwx), with jA's additional overrides.
const OPTIONS: &[&str] = &[
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=",
    "-c",
    "safe.bareRepository=explicit",
    "-c",
    "protocol.file.allow=never",
];
const PARAMETERS: &str = "'alias.remote-none=version' 'alias.remote-none.command=version' \
    'alias.remote-/.command=version' 'fetch.bundleURI=' 'help.autocorrect=0'";

fn remove(name: &str, host_auth: Option<&str>) -> bool {
    let key = name.to_ascii_uppercase();
    if matches!(
        key.as_str(),
        "GIT_DIR"
            | "GIT_WORK_TREE"
            | "GIT_COMMON_DIR"
            | "GIT_INDEX_FILE"
            | "GIT_CEILING_DIRECTORIES"
            | "GIT_DISCOVERY_ACROSS_FILESYSTEM"
            | "GIT_OBJECT_DIRECTORY"
            | "GIT_ALTERNATE_OBJECT_DIRECTORIES"
            | "GIT_SHALLOW_FILE"
            | "GIT_NAMESPACE"
            | "GIT_IMPLICIT_WORK_TREE"
            | "GIT_REFERENCE_BACKEND"
            | "GIT_CONFIG_COUNT"
            | "GIT_CONFIG_PARAMETERS"
            | "GIT_CONFIG_GLOBAL"
            | "GIT_CONFIG_SYSTEM"
            | "GIT_CONFIG"
    ) || ["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"]
        .iter()
        .any(|prefix| {
            key.strip_prefix(prefix).is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
        })
    {
        return true;
    }
    // vR/Z0i remove host, provider and telemetry inputs before Git starts.
    let key = key.replace('-', "_");
    let key = key.strip_prefix("INPUT_").unwrap_or(&key);
    key.starts_with("OTEL_")
        || key.starts_with("ANT_OTEL_")
        || key.starts_with("RYUZI_ARTIFACT_")
        || key.starts_with("RYUZI_BG_")
        || host_auth.is_some_and(|name| key.eq_ignore_ascii_case(name))
        || matches!(
            key,
            "ALL_INPUTS"
                | "RYUZI_OAUTH_TOKEN"
                | "RYUZI_SESSIONS_OAUTH_TOKEN"
                | "RYUZI_OAUTH_REFRESH_TOKEN"
                | "RYUZI_SESSION_ACCESS_TOKEN"
                | "RYUZI_SESSION_INGRESS_TOKEN_FILE"
                | "RYUZI_HOST_CREDS_FILE"
                | "RYUZI_OAUTH_TOKEN_FILE_DESCRIPTOR"
                | "RYUZI_GATEWAY_TOKEN_FILE_DESCRIPTOR"
                | "RYUZI_API_KEY_FILE_DESCRIPTOR"
                | "RYUZI_WEBSOCKET_AUTH_FILE_DESCRIPTOR"
                | "RYUZI_CLIENT_KEY_PASSPHRASE"
                | "RYUZI_RUNNER_MODEL_SOCKET"
                | "RYUZI_MARL_SORREL"
                | "RYUZI_ARTIFACTS_API_TOKEN"
                | "RYUZI_ARTIFACTS_API_BASE_URL"
                | "RYUZI_MEMORY_API_TOKEN"
                | "RYUZI_MEMORY_API_BASE_URL"
                | "RYUZI_SLACK_TAG_TOKEN"
                | "RYUZI_HFI_BEARER_TOKEN"
                | "RYUZI_BRIDGE_OAUTH_TOKEN"
                | "RYUZI_TRUSTED_DEVICE_TOKEN"
                | "RYUZI_MCP_SERVE_AUTH_TOKEN"
                | "RYUZI_MESSAGING_TOKEN"
                | "AGENT_PROXY_AUTH_TOKEN"
                | "CCR_AGENT_PROXY_TOKEN_FILE_DESCRIPTOR"
                | "ANTHROPIC_API_KEY"
                | "ANTHROPIC_AUTH_TOKEN"
                | "ANTHROPIC_CUSTOM_HEADERS"
                | "ANTHROPIC_FOUNDRY_API_KEY"
                | "ANTHROPIC_FOUNDRY_AUTH_TOKEN"
                | "ANTHROPIC_AWS_API_KEY"
                | "ANTHROPIC_IDENTITY_TOKEN"
                | "ANTHROPIC_IDENTITY_TOKEN_FILE"
                | "AWS_BEARER_TOKEN_BEDROCK"
                | "ENVIRONMENT_SERVICE_KEY"
                | "MCP_CLIENT_SECRET"
                | "MCP_XAA_IDP_CLIENT_SECRET"
                | "SELF_HOSTED_RUNNER_POOL_SECRET"
                | "SELF_HOSTED_RUNNER_ENVIRONMENT_SECRET"
        )
}

// J7e adds the host's provider inputs to vR's removal list.
fn remove_host_inputs(cmd: &mut Command) {
    let enabled = |name| {
        env::var(name).is_ok_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
    };
    if !enabled("RYUZI_PROVIDER_MANAGED_BY_HOST") {
        return;
    }
    cmd.env_remove("RYUZI_LAUNCHER_RUNS_API_KEY_HELPER");
    let bedrock = [
        "RYUZI_USE_BEDROCK",
        "RYUZI_USE_MANTLE",
        "RYUZI_USE_ANTHROPIC_AWS",
    ]
    .into_iter()
    .any(enabled);
    let managed = bedrock
        && [
            "RYUZI_HOST_AUTH_ENV_VAR",
            "AWS_BEARER_TOKEN_BEDROCK",
            "ANTHROPIC_AWS_API_KEY",
            "AWS_PROFILE",
            "AWS_CONFIG_FILE",
            "AWS_SHARED_CREDENTIALS_FILE",
        ]
        .iter()
        .any(|name| env::var_os(name).is_some_and(|v| !v.is_empty()));
    for name in [
        "AWS_ACCESS_KEY_ID",
        "AWS_SECRET_ACCESS_KEY",
        "AWS_SESSION_TOKEN",
    ] {
        if managed || env::var_os(name).is_some_and(|v| v.is_empty()) {
            cmd.env_remove(name);
        }
    }
    for name in [
        "AWS_PROFILE",
        "AWS_CONFIG_FILE",
        "AWS_SHARED_CREDENTIALS_FILE",
        "GOOGLE_APPLICATION_CREDENTIALS",
        "GOOGLE_CLOUD_PROJECT",
    ] {
        if env::var_os(name).is_some_and(|v| v.is_empty()) {
            cmd.env_remove(name);
        }
    }
}

fn command(program: &Path, working: &Path, path: &OsStr) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000 | 0x4); // CREATE_NO_WINDOW | CREATE_SUSPENDED
    }
    let host_auth = env::var("RYUZI_HOST_AUTH_ENV_VAR").ok();
    for (key, _) in env::vars_os() {
        if remove(&key.to_string_lossy(), host_auth.as_deref()) {
            cmd.env_remove(key);
        }
    }
    remove_host_inputs(&mut cmd);
    cmd.env(
        "PATH",
        if cfg!(windows) && path.is_empty() {
            OsStr::new(r"\\.\nul")
        } else {
            path
        },
    )
    .env("GIT_ALLOW_PROTOCOL", "/")
    .env("GIT_CONFIG_PARAMETERS", PARAMETERS)
    .env("GIT_NO_LAZY_FETCH", "1")
    .env("GIT_NO_REPLACE_OBJECTS", "1")
    .env("GIT_TERMINAL_PROMPT", "0")
    .env("GIT_LFS_SKIP_SMUDGE", "1")
    .env("GIT_SSH_COMMAND", "false")
    .env("LC_ALL", "C")
    .env("LANGUAGE", "C")
    .env("GIT_LITERAL_PATHSPECS", "")
    .env("GIT_TRACE2", "0")
    .env("GIT_TRACE2_PERF", "0")
    .env("GIT_TRACE2_EVENT", "0")
    .args(OPTIONS)
    .args(["ls-files", "--error-unmatch", "--"])
    .arg(format!(":(icase){}", settings::LOCAL_FILE))
    .current_dir(working)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    cmd
}

fn run(program: &Path, working: &Path, path: &OsStr) -> Process {
    let mut child = match command(program, working, path).spawn() {
        Ok(child) => child,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Process::Missing,
        Err(_) => return Process::Error,
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    // Git for Windows can be a launcher. Time out the whole command,
    // including any child that inherited the output pipe.
    #[cfg(windows)]
    let job = crate::adapters::output::tools::job::Job::new();
    #[cfg(windows)]
    if job.start(&child).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return Process::Error;
    }
    // Drain while waiting. A child of a launcher can inherit the pipe, so
    // waiting for EOF must respect the same deadline as waiting for Git.
    let stderr = child.stderr.take().unwrap();
    let (send, recv) = mpsc::channel();
    let reader = thread::Builder::new().spawn(move || {
        let mut bytes = Vec::new();
        let result = stderr
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = send.send(result);
    });
    let failure = loop {
        if reader.is_err() {
            break Process::Error;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break Process::Timeout;
        }
        match child.try_wait() {
            Ok(None) => thread::sleep(remaining.min(Duration::from_millis(10))),
            Err(_) => break Process::Error,
            Ok(Some(status)) => {
                let Some(code) = status.code() else {
                    return Process::Signal;
                };
                return match recv.recv_timeout(remaining) {
                    Ok(Ok(bytes)) if bytes.len() <= 1_048_576 => {
                        Process::Exit(code, String::from_utf8_lossy(&bytes).into_owned())
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => Process::Timeout,
                    _ => Process::Error,
                };
            }
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    failure
}
