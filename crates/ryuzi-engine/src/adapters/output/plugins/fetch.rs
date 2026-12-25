//! Fetching a marketplace: a clone from GitHub or another git server, and a download from a web
//! address (fixtures/extensions/plugin-marketplace-git-sources-print.json and
//! plugin-marketplace-url-and-file-sources-print.json). What is fetched goes to a folder of its own
//! beside the marketplaces, which is deleted unless it takes a marketplace's place.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use url::Url;

use super::{decoded, engine, Refusal};
use crate::adapters::output::files;
use crate::adapters::output::git::unattended::{self, unattended_ssh, Unfinished};
use crate::adapters::output::http::{self, Endpoint, Failure};
use crate::adapters::output::process;
use crate::application::retry::Interrupt;
use crate::domain::plugin::market;
use crate::domain::plugin::market_address::{self as address, CloneFailure};
use crate::domain::plugin::market_source::github_addresses;
use crate::domain::plugin::printable;

/// How long the question whether GitHub lets this user in over SSH may take. ssh itself gives up
/// connecting after two seconds.
const SSH_PROBE_LIMIT: Duration = Duration::from_secs(3);

/// How long a download may take, its redirects included.
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(10);

/// How many redirects a download follows.
const REDIRECTS: usize = 21;

/// How large a marketplace file may be.
const DOWNLOAD_SIZE: u64 = 10 * 1024 * 1024;

/// Variables that would point git at another repository than the one it is told.
const REPOSITORY_VARIABLES: [&str; 9] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_CONFIG",
];

/// Settings of every git that meets a remote: no protocol that runs a program or carries no
/// protection, and no hook.
const SETTINGS: [&str; 16] = [
    "-c",
    "protocol.ext.allow=never",
    "-c",
    "protocol.fd.allow=never",
    "-c",
    "protocol.git.allow=never",
    "-c",
    "protocol.ftp.allow=never",
    "-c",
    "protocol.ftps.allow=never",
    "-c",
    "core.longpaths=true",
    "-c",
    "core.fsmonitor=false",
    "-c",
    if cfg!(windows) {
        "core.hooksPath=NUL"
    } else {
        "core.hooksPath=/dev/null"
    },
];

/// Whether the variable `name` is set to something that means yes.
pub(super) fn is_on(name: &str) -> bool {
    env::var(name).is_ok_and(|value| {
        ["1", "true", "yes", "on"].contains(&value.trim().to_ascii_lowercase().as_str())
    })
}

/// What was fetched and has no place yet. It is deleted when it gets none.
pub(super) struct Fresh {
    path: PathBuf,
    /// The path without its random end, by which messages name it.
    named: PathBuf,
}

impl Fresh {
    /// A place in `folder` for what will be known as `name`.
    fn new(folder: &Path, name: &str) -> Fresh {
        Fresh {
            path: folder.join(format!("{name}..~{}", random_letters())),
            named: folder.join(name),
        }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// `path`, which is in what was fetched, as messages name it.
    pub(super) fn shown(&self, path: &Path) -> PathBuf {
        match path.strip_prefix(&self.path) {
            Ok(rest) => self.named.join(rest),
            Err(_) => path.to_owned(),
        }
    }

    /// Whether it is already called `name`, so that nothing has to say it moves.
    pub(super) fn is_named(&self, name: &str) -> bool {
        self.named.file_name() == Some(name.as_ref())
    }

    /// Puts it at `to`, in place of what is there. What was there comes back if it cannot be.
    pub(super) fn take_the_place_of(self, to: &Path) -> io::Result<()> {
        let mut aside = to.as_os_str().to_owned();
        aside.push(format!("..~{}", random_letters()));
        let aside = PathBuf::from(aside);
        let had = fs::symlink_metadata(to).is_ok();
        if had {
            renamed(to, &aside)?;
        }
        if let Err(error) = renamed(&self.path, to) {
            if had {
                let _ = renamed(&aside, to);
            }
            return Err(error);
        }
        delete(&aside);
        Ok(())
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        delete(&self.path);
    }
}

/// Renames, trying again for a moment: a program that looks at new files, such as a virus
/// scanner, keeps a folder from being renamed while it does.
fn renamed(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied && tries < 40 => {
                tries += 1;
                thread::sleep(Duration::from_millis(50));
            }
            done => return done,
        }
    }
}

/// Deletes the file, folder or link `path`, if it is there; a link's target stays.
pub(super) fn delete(path: &Path) {
    for _ in 0..40 {
        let done = match fs::symlink_metadata(path) {
            Err(_) => return,
            Ok(found) if found.is_dir() => fs::remove_dir_all(path),
            Ok(_) => fs::remove_file(path).or_else(|_| fs::remove_dir(path)),
        };
        if done.is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Six random letters, without the vowels and those that read alike.
fn random_letters() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    const LETTERS: &[u8] = b"bcdfghjkmpqvwxyz";
    let mut bytes = [0u8; 6];
    let _ = SystemRandom::new().fill(&mut bytes);
    bytes
        .iter()
        .map(|byte| char::from(LETTERS[usize::from(*byte) % LETTERS.len()]))
        .collect()
}

/// What a fetch came to.
pub(super) enum Fetched {
    New(Fresh),
    /// The copy that is there is the newest.
    Unchanged,
    /// The remote cannot be reached, and `RYUZI_PLUGIN_KEEP_MARKETPLACE_ON_FAILURE` keeps the copy.
    Kept,
}

/// One marketplace's fetch. `folder` is the profile's `plugins/marketplaces`, which is there.
pub(super) struct Fetch<'a> {
    folder: &'a Path,
    limit: Duration,
    stop: &'a Interrupt,
    /// What it did so far, as the command tells it.
    pub(super) progress: Vec<String>,
    git: Option<PathBuf>,
    /// The `GIT_SSH_COMMAND` of its gits, once asked for.
    ssh: Option<Option<String>>,
}

impl<'a> Fetch<'a> {
    pub(super) fn new(folder: &'a Path, stop: &'a Interrupt) -> Fetch<'a> {
        Fetch {
            folder,
            limit: address::time_limit(env::var("RYUZI_PLUGIN_GIT_TIMEOUT_MS").ok().as_deref()),
            stop,
            progress: Vec::new(),
            git: files::find_on_path(if cfg!(windows) { "git.exe" } else { "git" }),
            ssh: None,
        }
    }

    fn says(&mut self, line: String) {
        self.progress.push(line);
    }

    /// Fetches `source`, a GitHub, git or web address. `known` is the name of the marketplace that
    /// it refreshes; with `probe`, which needs a copy, a git remote is asked first whether it has
    /// anything newer.
    pub(super) fn fetch(
        &mut self,
        source: &Value,
        known: Option<&str>,
        probe: bool,
    ) -> Result<Fetched, Refusal> {
        let text = |key: &str| source.get(key).and_then(Value::as_str);
        match (text("source"), text("repo"), text("url")) {
            (Some("github"), Some(repo), _) => self.github(source, repo, known, probe),
            (Some("git"), _, Some(url)) => {
                allowed(source)?;
                let now = process::now_ms();
                let name = known.map_or_else(
                    || format!("temp_git_{now}_{}", random_letters()),
                    str::to_owned,
                );
                self.attempt(source, url, &name, probe)
                    .map_err(Refusal::from)
            }
            (Some("url"), _, Some(url)) => self.download(url, known).map(Fetched::New),
            _ => Err(Refusal::NotRefreshable),
        }
    }

    /// A repository of GitHub is tried over one of SSH and HTTPS and then the other: SSH first
    /// when GitHub lets this user in with the keys that are there. With
    /// `RYUZI_PLUGIN_PREFER_HTTPS` only HTTPS is tried.
    fn github(
        &mut self,
        source: &Value,
        repo: &str,
        known: Option<&str>,
        probe: bool,
    ) -> Result<Fetched, Refusal> {
        let name = known.map_or_else(|| repo.replace('/', "-"), str::to_owned);
        let [ssh, https] = github_addresses(repo);
        if is_on("RYUZI_PLUGIN_PREFER_HTTPS") {
            if known.is_none() {
                self.says(format!("Cloning via HTTPS: {https}"));
            }
            return self
                .attempt(source, &https, &name, probe)
                .map_err(Refusal::from);
        }
        let ssh_first = self.lets_in_over_ssh();
        let mut sides = [("HTTPS", https), ("SSH", ssh)];
        if ssh_first {
            sides.reverse();
        }
        let [(first, url), (second, other)] = &sides;
        if known.is_none() {
            self.says(match ssh_first {
                true => format!("Cloning via SSH: {url}"),
                false => format!("SSH not configured, cloning via HTTPS: {url}"),
            });
        }
        let failed = match self.attempt(source, url, &name, probe) {
            Err(Attempt::Failed(failed)) => failed,
            other => return other.map_err(Refusal::from),
        };
        if known.is_none() {
            self.says(format!(
                "{first} clone failed, retrying with {second}: {other}"
            ));
        }
        let again = match self.attempt(source, other, &name, probe) {
            Err(Attempt::Failed(failed)) => failed,
            other => return other.map_err(Refusal::from),
        };
        if failed == again {
            return Err(Attempt::Failed(again).into());
        }
        Err(Refusal::Fetch {
            words: format!(
                "Fetching the marketplace from GitHub failed on both attempts. {first} ({url}): \
                 {}\n\n{second} ({other}): {}",
                failed.words, again.words
            ),
            code: None,
        })
    }

    /// Whether GitHub says it knows the user of the SSH keys that are there. ssh asks nobody, and
    /// a host key it does not know yet means no.
    fn lets_in_over_ssh(&self) -> bool {
        let Some(ssh) = files::find_on_path(if cfg!(windows) { "ssh.exe" } else { "ssh" }) else {
            return false;
        };
        let args = [
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=2",
            "-o",
            "StrictHostKeyChecking=yes",
            "git@github.com",
        ];
        let command = unattended::command(&ssh, self.folder, &args);
        let stop = || self.stop.is_set();
        unattended::run(command, SSH_PROBE_LIMIT, &stop).is_ok_and(|output| {
            let said = [output.stdout, output.stderr].concat();
            output.status.code() == Some(1)
                && String::from_utf8_lossy(&said).contains("successfully authenticated")
        })
    }

    /// Clones `url` for `name`, unless `probe` finds nothing newer there.
    fn attempt(
        &mut self,
        source: &Value,
        url: &str,
        name: &str,
        probe: bool,
    ) -> Result<Fetched, Attempt> {
        let limit = address::seconds(self.limit);
        self.says(format!("Refreshing marketplace cache (timeout: {limit}s)…"));
        let reference = source.get("ref").and_then(Value::as_str);
        if probe {
            match self.newest(url, reference) {
                Ok(newest) => {
                    let here = head_commit(&self.folder.join(name));
                    if here.is_some() && here == newest {
                        return Ok(Fetched::Unchanged);
                    }
                }
                Err(Attempt::Stopped) => return Err(Attempt::Stopped),
                Err(Attempt::Failed(_)) => {
                    if is_on("RYUZI_PLUGIN_KEEP_MARKETPLACE_ON_FAILURE") {
                        return Ok(Fetched::Kept);
                    }
                }
            }
        }
        self.says(format!(
            "Cloning repository (timeout: {limit}s): {}{}",
            address::printed(url),
            reference.map_or_else(String::new, |name| format!(" (ref: {})", printable(name)))
        ));
        let sparse: Vec<&str> = source
            .get("sparsePaths")
            .and_then(Value::as_array)
            .map(|paths| paths.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let fresh = Fresh::new(self.folder, name);
        let to = fresh.path().to_string_lossy().into_owned();
        let mut args = vec!["clone", "--depth", "1"];
        args.extend(match sparse.is_empty() {
            true => &["--no-recurse-submodules"][..],
            false => &["--filter=blob:none", "--no-checkout"],
        });
        // The next word is the branch's name, whatever it reads like.
        if let Some(reference) = reference {
            args.extend(["--branch", reference]);
        }
        args.extend(["--", url, &to]);
        self.git(url, self.folder, &args)?;
        if !sparse.is_empty() {
            let mut set = vec!["sparse-checkout", "set", "--cone", "--"];
            set.extend(sparse);
            for (what, args) in [
                ("sparse-checkout", &set[..]),
                ("read-tree", &["read-tree", "-u", "--reset", "HEAD"]),
            ] {
                self.checkout_step(url, what, fresh.path(), args)?;
            }
        }
        Ok(Fetched::New(fresh))
    }

    /// The commit a clone of `url` at `reference` would have now.
    fn newest(&mut self, url: &str, reference: Option<&str>) -> Result<Option<String>, Attempt> {
        let names = match reference {
            None => vec!["HEAD".to_owned()],
            Some(reference) => vec![
                format!("refs/heads/{reference}"),
                format!("refs/tags/{reference}^{{}}"),
                format!("refs/tags/{reference}"),
            ],
        };
        let mut args = vec!["ls-remote", "--", url];
        args.extend(names.iter().map(String::as_str));
        let listed = self.git(url, self.folder, &args)?;
        // A branch wins over a tag, and the commit a tag names over the tag itself.
        Ok(names.iter().find_map(|name| {
            listed
                .lines()
                .filter_map(|line| line.split_once('\t'))
                .find(|(_, found)| found == name)
                .map(|(commit, _)| commit.to_owned())
        }))
    }

    /// What git prints for `args`, which name `url`, in `dir`.
    fn git(&mut self, url: &str, dir: &Path, args: &[&str]) -> Result<String, Attempt> {
        let Some(command) = self.command(dir, args) else {
            return Err(Attempt::Failed(address::no_git()));
        };
        let stop = || self.stop.is_set();
        match unattended::run(command, self.limit, &stop) {
            Ok(output) if output.status.success() => {
                Ok(String::from_utf8_lossy(&output.stdout).into_owned())
            }
            Ok(output) => Err(Attempt::Failed(address::clone_failure(
                url,
                &String::from_utf8_lossy(&output.stderr),
                output.status.code(),
            ))),
            Err(why) => Err(self.unfinished(url, why)),
        }
    }

    /// One of the steps that check out a part of the clone in `dir`.
    fn checkout_step(
        &mut self,
        url: &str,
        what: &str,
        dir: &Path,
        args: &[&str],
    ) -> Result<(), Attempt> {
        let Some(command) = self.command(dir, args) else {
            return Err(Attempt::Failed(address::no_git()));
        };
        let stop = || self.stop.is_set();
        match unattended::run(command, self.limit, &stop) {
            Ok(output) if output.status.success() => Ok(()),
            Ok(output) => {
                let said = address::scrubbed(&String::from_utf8_lossy(&output.stderr), url);
                let words = format!("git {what} failed: {said}");
                Err(Attempt::Failed(address::failed(words, None)))
            }
            Err(why) => Err(self.unfinished(url, why)),
        }
    }

    fn unfinished(&self, url: &str, why: Unfinished) -> Attempt {
        match why {
            // Nothing of git's is cut off.
            Unfinished::Stopped | Unfinished::Overflowed => Attempt::Stopped,
            Unfinished::TimedOut(said) => {
                Attempt::Failed(address::clone_timed_out(url, &said, self.limit))
            }
            Unfinished::Failed(error) if error.kind() == io::ErrorKind::NotFound => {
                Attempt::Failed(address::no_git())
            }
            Unfinished::Failed(error) => Attempt::Failed(address::failed(error.to_string(), None)),
        }
    }

    /// git for `args` in `dir`, if there is one. It asks nobody, and its ssh neither asks nor
    /// takes a host key it does not know; the user's own ssh command stays, with that added.
    fn command(&mut self, dir: &Path, args: &[&str]) -> Option<Command> {
        let program = self.git.clone()?;
        let ssh = match &self.ssh {
            Some(ssh) => ssh.clone(),
            None => {
                let ssh = self.ssh_command(&program);
                self.ssh = Some(ssh.clone());
                ssh
            }
        };
        let args: Vec<&str> = SETTINGS
            .iter()
            .copied()
            .chain(args.iter().copied())
            .collect();
        let mut command = self.plain(&program, dir, &args);
        if let Some(ssh) = ssh {
            command.env("GIT_SSH_COMMAND", ssh).env_remove("GIT_SSH");
        }
        Some(command)
    }

    /// git in `dir` that looks for no repository above it.
    fn plain(&self, program: &Path, dir: &Path, args: &[&str]) -> Command {
        let mut command = unattended::command(program, dir, args);
        for name in REPOSITORY_VARIABLES {
            command.env_remove(name);
        }
        let above = dir.parent().unwrap_or(dir);
        command.env("GIT_CEILING_DIRECTORIES", above);
        command
    }

    fn ssh_command(&self, program: &Path) -> Option<String> {
        let var = |name: &str| env::var(name).ok();
        let configured = || {
            let args = ["config", "--null", "--get", "core.sshCommand"];
            let command = self.plain(program, self.folder, &args);
            let stop = || self.stop.is_set();
            let output = unattended::run(command, self.limit, &stop).ok()?;
            let said = String::from_utf8_lossy(&output.stdout).into_owned();
            let value = said.split_once('\0').map(|(value, _)| value.to_owned());
            value.filter(|_| output.status.success())
        };
        let ssh = unattended_ssh(
            var("GIT_SSH_COMMAND").as_deref(),
            var("GIT_SSH").as_deref(),
            var("GIT_SSH_VARIANT").as_deref(),
            configured,
        )?;
        Some(match ssh.ends_with("-o BatchMode=yes") {
            true => ssh + " -o StrictHostKeyChecking=yes",
            false => ssh,
        })
    }

    /// Downloads the marketplace file at `url` for `known`, or for a marketplace that has no name
    /// yet, and checks it against the schema.
    fn download(&mut self, url: &str, known: Option<&str>) -> Result<Fresh, Refusal> {
        let shown = address::printed(url);
        self.says(format!("Downloading marketplace from {shown}"));
        let failed = |words: String| Refusal::Fetch { words, code: None };
        let bytes = match self.get(url, &shown) {
            _ if self.stop.is_set() => return Err(Refusal::Interrupted),
            Ok(bytes) => bytes,
            Err(refusal) => return Err(refusal),
        };
        self.says("Validating marketplace data".into());
        let text = decoded(&bytes);
        // What is not JSON is the text it is.
        let manifest = engine::parse(&text).unwrap_or(Value::String(text));
        let issues = market::issues(&manifest);
        if !issues.is_empty() {
            return Err(Refusal::Fetch {
                words: format!("Invalid marketplace schema from URL: {}", issues.join(", ")),
                code: Some("manifest_invalid"),
            });
        }
        self.says("Saving marketplace to cache".into());
        let name = known.map_or_else(|| format!("temp_{}", process::now_ms()), str::to_owned);
        let fresh = Fresh::new(self.folder, &name);
        let text = serde_json::to_string_pretty(&manifest).map_err(|e| failed(e.to_string()))?;
        fs::write(fresh.path(), text).map_err(|e| failed(e.to_string()))?;
        Ok(fresh)
    }

    /// The body at `url`, following the redirects that `may_lead_to` allows. The user and password
    /// of `url` go with the first request only
    /// (fixtures/extensions/plugin-marketplace-edges-print.json, url-moved-user and url-loop).
    fn get(&self, url: &str, shown: &str) -> Result<Vec<u8>, Refusal> {
        let failed = |why: &str| Refusal::Fetch {
            words: format!("Failed to download marketplace from {shown}: {why}"),
            code: None,
        };
        let began = Instant::now();
        let late = || {
            failed(&format!(
                "timeout of {}ms exceeded",
                DOWNLOAD_LIMIT.as_millis()
            ))
        };
        let first = Url::parse(url).map_err(|_| failed("Invalid URL"))?;
        let mut at = first.clone();
        for hop in 0..=REDIRECTS {
            let left = DOWNLOAD_LIMIT.saturating_sub(began.elapsed());
            if left.is_zero() {
                return Err(late());
            }
            let endpoint = origin(&at).ok_or_else(|| failed("Invalid URL"))?;
            let mut headers = vec![
                ("Accept", "application/json, text/plain, */*"),
                ("User-Agent", "Ryuzi-Plugin-Manager"),
                ("Accept-Encoding", "gzip, deflate, br"),
            ];
            let sign_in = authorization(&first).filter(|_| hop == 0);
            if let Some(sign_in) = &sign_in {
                headers.push(("Authorization", sign_in));
            }
            let path = &at[url::Position::BeforePath..url::Position::AfterQuery];
            let response =
                http::request_once(&endpoint, path, &headers, None, left, Some(self.stop));
            let response = match response {
                Ok(response) => response,
                Err(_) if began.elapsed() >= DOWNLOAD_LIMIT => return Err(late()),
                Err(Failure::Connect(error)) => {
                    let detail = match error.kind() {
                        io::ErrorKind::ConnectionRefused => format!(
                            "connect ECONNREFUSED {}:{}",
                            at.host_str().unwrap_or_default(),
                            at.port_or_known_default().unwrap_or_default()
                        ),
                        _ => error.to_string(),
                    };
                    return Err(Refusal::Fetch {
                        words: format!(
                            "Could not connect to {shown}. Please check your internet connection \
                             and verify the URL is correct.\n\nTechnical details: {detail}"
                        ),
                        code: None,
                    });
                }
                Err(Failure::Exchange(error)) => return Err(failed(&error.to_string())),
            };
            let status = response.status;
            let location = response.header("location").map(str::to_owned);
            if let (301 | 302 | 303 | 307 | 308, Some(location)) = (status, location) {
                let next = at.join(&location).map_err(|_| failed("Invalid URL"))?;
                if !address::may_lead_to(&first, &next) {
                    return Err(Refusal::Fetch {
                        words: format!(
                            "Marketplace catalog redirected to a disallowed URL and was refused \
                             \u{2014} a server-chosen cross-origin redirect must use https:// and \
                             must not point at a loopback, link-local, or cloud-metadata host \
                             (only a hop that stays on the origin you started from is exempt): {}",
                            address::printed(next.as_str())
                        ),
                        code: None,
                    });
                }
                at = next;
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(Refusal::Fetch {
                    words: format!(
                        "HTTP {status} error while downloading marketplace from {shown}. The \
                         marketplace file may not exist at this URL.\n\nTechnical details: \
                         Request failed with status code {status}"
                    ),
                    code: match status {
                        401 | 403 => Some("download_refused"),
                        404 => Some("download_not_found"),
                        _ => None,
                    },
                });
            }
            let mut bytes = Vec::new();
            let read = response
                .body()
                .take(DOWNLOAD_SIZE + 1)
                .read_to_end(&mut bytes);
            return match read {
                Err(_) if began.elapsed() >= DOWNLOAD_LIMIT => Err(late()),
                Err(error) => Err(failed(&error.to_string())),
                Ok(_) if bytes.len() as u64 > DOWNLOAD_SIZE => Err(failed(&format!(
                    "maxContentLength size of {DOWNLOAD_SIZE} exceeded"
                ))),
                Ok(_) => Ok(bytes),
            };
        }
        Err(failed("Maximum number of redirects exceeded"))
    }
}

/// The server of `url`, without its user and path.
fn origin(url: &Url) -> Option<Endpoint> {
    let mut plain = url.clone();
    plain.set_username("").ok()?;
    plain.set_password(None).ok()?;
    Endpoint::parse(&plain[..url::Position::BeforePath])
}

/// The `Authorization` header for the user and password of `url`, if it has them.
fn authorization(url: &Url) -> Option<String> {
    use base64::Engine;
    // The parser wrote what it could not keep as percent escapes.
    let plain = |text: &str| {
        let mut bytes = Vec::new();
        let mut rest = text.as_bytes();
        while let Some((&first, after)) = rest.split_first() {
            let escape = after.get(..2).filter(|_| first == b'%');
            let escape = escape.and_then(|hex| std::str::from_utf8(hex).ok());
            let decoded = escape.and_then(|hex| u8::from_str_radix(hex, 16).ok());
            bytes.push(decoded.unwrap_or(first));
            rest = &after[if decoded.is_some() { 2 } else { 0 }..];
        }
        bytes
    };
    let password = url.password().unwrap_or_default();
    if url.username().is_empty() && password.is_empty() {
        return None;
    }
    let pair = [&plain(url.username())[..], b":", &plain(password)].concat();
    let encoded = base64::engine::general_purpose::STANDARD.encode(pair);
    Some(format!("Basic {encoded}"))
}

/// Refuses the address of `source` when git may not be given it.
pub(super) fn allowed(source: &Value) -> Result<(), Refusal> {
    let git = source["source"] == "git";
    let url = source["url"].as_str().filter(|_| git);
    match url.and_then(address::refusal) {
        Some(words) => Err(Refusal::Address(words)),
        None => Ok(()),
    }
}

/// Why one attempt to clone gave nothing.
#[derive(Debug)]
enum Attempt {
    Stopped,
    Failed(CloneFailure),
}

impl From<Attempt> for Refusal {
    fn from(attempt: Attempt) -> Refusal {
        match attempt {
            Attempt::Stopped => Refusal::Interrupted,
            Attempt::Failed(CloneFailure { words, code }) => Refusal::Fetch { words, code },
        }
    }
}

/// The commit of the repository that `folder` is in, its own or one above it.
pub(super) fn repository_commit(folder: &Path) -> Option<String> {
    let there = |dir: &&Path| dir.join(".git").exists();
    folder.ancestors().find(there).and_then(head_commit)
}

/// The commit the checkout in `dir` is at.
pub(super) fn head_commit(dir: &Path) -> Option<String> {
    let mut git = dir.join(".git");
    // A worktree's names the folder that has its HEAD, which names the one that has the branches.
    if let Ok(text) = fs::read_to_string(&git) {
        git = dir.join(text.strip_prefix("gitdir:")?.trim());
    }
    let common = fs::read_to_string(git.join("commondir")).unwrap_or_default();
    let read = |name: &str| {
        fs::read_to_string(git.join(name))
            .or_else(|_| fs::read_to_string(git.join(common.trim()).join(name)))
            .ok()
    };
    let head = read("HEAD")?;
    let commit = match head.trim().strip_prefix("ref: ") {
        None => head.trim().to_owned(),
        Some(name) => match read(name) {
            Some(commit) => commit.trim().to_owned(),
            None => read("packed-refs")?
                .lines()
                .filter_map(|line| line.split_once(' '))
                .find(|(_, found)| *found == name)
                .map(|(commit, _)| commit.to_owned())?,
        },
    };
    let hex = commit.len() >= 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit());
    hex.then_some(commit)
}
