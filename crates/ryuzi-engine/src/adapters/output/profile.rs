//! The global state file, `.ryuzi.json` (ADR 0004): in `RYUZI_CONFIG_DIR` when it is set, and
//! otherwise in the home directory. Trust is recorded under `projects`, keyed by the Workspace's
//! absolute path with forward slashes, as `hasTrustDialogAccepted`.

use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use crate::application::workspace::Profile;
use crate::domain::renderer::{BootRecord, Disabled, Pending, Strikes};

/// The global state file as it was read at launch.
pub struct GlobalState {
    path: PathBuf,
    state: Map<String, Value>,
}

impl GlobalState {
    /// Reads the global state file. `None` when there is no profile location, or when the file is
    /// missing or is not a JSON object: such a profile has not completed onboarding.
    pub fn load() -> Option<GlobalState> {
        GlobalState::read(state_file()?)
    }

    /// The global state of an interactive launch: the file as `load` reads it, or an empty state
    /// when the file is missing, which a first launch onboards and then writes. `None` when there
    /// is no profile location or the file is not a JSON object.
    pub fn launch() -> Option<GlobalState> {
        let path = state_file()?;
        match fs::metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Some(GlobalState {
                path,
                state: Map::new(),
            }),
            _ => GlobalState::read(path),
        }
    }

    fn read(path: PathBuf) -> Option<GlobalState> {
        let bytes = fs::read(&path).ok()?;
        match serde_json::from_slice(&bytes).ok()? {
            Value::Object(state) => Some(GlobalState { path, state }),
            _ => None,
        }
    }

    /// Whether the `projects` entry of `folder` approves instruction imports from outside the
    /// working directory: `hasAgentsMdExternalIncludesApproved` (ADR 0043).
    pub fn approves_external_imports(&self, folder: &Path) -> bool {
        self.state
            .get("projects")
            .and_then(|projects| projects.get(project_key(folder)))
            .and_then(|project| project.get(IMPORTS_APPROVED))
            == Some(&Value::Bool(true))
    }

    /// Whether the `projects` entry of `folder` approves those imports or says that the external
    /// imports dialog was shown, so that it is not shown again (ADR 0043).
    pub fn external_imports_answered(&self, folder: &Path) -> bool {
        imports_answered(&self.state, folder)
    }
}

impl Profile for GlobalState {
    fn onboarded(&self) -> bool {
        self.state.get("hasCompletedOnboarding") == Some(&Value::Bool(true))
    }

    /// Writes the file as an empty object when it is missing, and then keeps a copy of it in the
    /// profile's `backups` folder, as the comparator backs up `.claude.json` at its first write
    /// (fixtures/terminal/first-run-120x40.json, the first step's files).
    fn start_onboarding(&mut self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Serialize the existence check and replacement with other launches' updates.
        let _lock = Lock::take(&self.path, |lock| File::create_new(lock))?;
        if self.path.try_exists()? {
            return Ok(());
        }
        replace(&self.path, |file| file.write_all(b"{}\n"))?;
        self.state = Map::new();
        back_up(&self.path).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("Could not back up {}: {error}", self.path.display()),
            )
        })
    }

    fn complete_onboarding(&mut self, version: &str) -> io::Result<()> {
        self.state = update_file(&self.path, |state| {
            state.insert("hasCompletedOnboarding".into(), Value::Bool(true));
            state.insert(
                "lastOnboardingVersion".into(),
                Value::String(version.into()),
            );
        })?;
        Ok(())
    }

    fn accepted(&self, folder: &Path) -> bool {
        trusts(&self.state, folder)
    }

    /// Reads the file again, so that what another launch wrote since this one read it is kept,
    /// adds the trust record and replaces the file. A failure names the file.
    fn record_trust(&mut self, folder: &Path) -> io::Result<()> {
        self.state = update_file(&self.path, |state| add_trust(state, folder))?;
        Ok(())
    }
}

/// Reads the global state file at `path` afresh, applies `change` and replaces the file when
/// anything changed, all while holding the file's lock, so that no other launch's write falls
/// between the read and the replacement. Returns the state as changed. A failure names the file.
fn update_file(
    path: &Path,
    change: impl FnOnce(&mut Map<String, Value>),
) -> io::Result<Map<String, Value>> {
    update(path, ObjectFile::Existing, change, |lock| {
        File::create_new(lock)
    })
}

/// As the global state file is updated, the JSON object file at `path`, which is empty when it
/// is missing: written only when `change` changed it.
pub fn update_object(
    path: &Path,
    change: impl FnOnce(&mut Map<String, Value>),
) -> io::Result<Map<String, Value>> {
    update(path, ObjectFile::Create, change, |lock| {
        File::create_new(lock)
    })
}

/// The same locked update for .mcp.json, whose recorded format omits the final LF.
pub(super) fn update_project_peers(
    path: &Path,
    change: impl FnOnce(&mut Map<String, Value>),
) -> io::Result<Map<String, Value>> {
    update(path, ObjectFile::ProjectPeers, change, |lock| {
        File::create_new(lock)
    })
}

/// Only disposable caches may replace an unreadable JSON document. One larger than `limit` bytes,
/// or not a JSON object, is read as empty and replaced.
pub(super) fn update_cache(
    path: &Path,
    limit: u64,
    change: impl FnOnce(&mut Map<String, Value>),
) -> io::Result<Map<String, Value>> {
    update(path, ObjectFile::Cache(limit), change, |lock| {
        File::create_new(lock)
    })
}

/// A disposable cache at `path`, never read past `limit` bytes: empty when missing, and `None`
/// when it is larger or not a JSON object.
pub(super) fn read_cache(path: &Path, limit: u64) -> io::Result<Option<Map<String, Value>>> {
    let file = match File::open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Some(Map::new())),
        file => file?,
    };
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Ok(None);
    }
    Ok(match serde_json::from_slice(&bytes) {
        Ok(Value::Object(state)) => Some(state),
        _ => None,
    })
}

#[derive(Clone, Copy)]
enum ObjectFile {
    Cache(u64),
    Existing,
    Create,
    ProjectPeers,
}

pub(super) fn read_object(path: &Path, missing_is_empty: bool) -> io::Result<Map<String, Value>> {
    let named =
        |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", path.display()));
    let bytes = match fs::read(path) {
        Err(error) if missing_is_empty && error.kind() == io::ErrorKind::NotFound => {
            return Ok(Map::new())
        }
        read => read.map_err(named)?,
    };
    match serde_json::from_slice(&bytes) {
        Ok(Value::Object(state)) => Ok(state),
        Ok(_) => Err(named(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a JSON object",
        ))),
        Err(error) => Err(named(io::Error::new(io::ErrorKind::InvalidData, error))),
    }
}

fn update(
    path: &Path,
    kind: ObjectFile,
    change: impl FnOnce(&mut Map<String, Value>),
    create_lock: impl FnMut(&Path) -> io::Result<File>,
) -> io::Result<Map<String, Value>> {
    let named =
        |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", path.display()));
    let _lock = Lock::take(path, create_lock).map_err(named)?;
    let (mut state, ignored) = match kind {
        ObjectFile::Cache(limit) => match read_cache(path, limit).map_err(named)? {
            Some(state) => (state, false),
            None => (Map::new(), true),
        },
        _ => (
            read_object(path, !matches!(kind, ObjectFile::Existing))?,
            false,
        ),
    };
    let before = state.clone();
    change(&mut state);
    if ignored || state != before {
        let mut text = serde_json::to_string_pretty(&state)?;
        if !matches!(kind, ObjectFile::ProjectPeers) {
            text.push('\n');
        }
        replace(path, |file| file.write_all(text.as_bytes())).map_err(named)?;
    }
    Ok(state)
}

/// How long a write may hold the lock of the global state file. A lock older than this was left
/// by a launch that stopped while it held it.
const LOCK_STALE: Duration = Duration::from_secs(10);

/// The lock every write of a global state file, and of a Workspace's scheduled jobs, holds: the
/// file `<its name>.lock` beside it, which only one launch at a time can create. Removed when
/// dropped.
pub(super) struct Lock(PathBuf);

impl Lock {
    /// Takes the lock of the file at `path`, waiting while another launch holds it. A lock older
    /// than `LOCK_STALE` is removed first.
    pub(super) fn take(
        path: &Path,
        mut create: impl FnMut(&Path) -> io::Result<File>,
    ) -> io::Result<Lock> {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".lock");
        let lock = path.with_file_name(name);
        let started = Instant::now();
        let mut retries = 3;
        loop {
            match create(&lock) {
                Ok(_) => return Ok(Lock(lock)),
                // Another launch holds the lock, or is removing it.
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::AlreadyExists | io::ErrorKind::PermissionDenied
                    ) =>
                {
                    let age = match fs::metadata(&lock) {
                        Ok(lock) => lock.modified().ok().and_then(|at| at.elapsed().ok()),
                        // Windows can deny creation while the previous writer deletes
                        // the lock. Retry briefly before deciding the folder refuses it.
                        Err(gone)
                            if gone.kind() == io::ErrorKind::NotFound
                                && error.kind() == io::ErrorKind::PermissionDenied =>
                        {
                            if retries == 0 {
                                return Err(error);
                            }
                            retries -= 1;
                            None
                        }
                        Err(_) => None,
                    };
                    match age {
                        Some(age) if age > LOCK_STALE => match fs::remove_file(&lock) {
                            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                                return Err(error)
                            }
                            _ => {}
                        },
                        None if started.elapsed() > LOCK_STALE => return Err(error),
                        _ => thread::sleep(Duration::from_millis(5)),
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Applies `change` to the boot record of the global state file, read afresh, and writes the
/// file when the record changed. Without a profile location, `change` sees an empty record and
/// nothing is written.
pub fn change_boot_record<T>(change: impl FnOnce(&mut BootRecord) -> T) -> io::Result<T> {
    let Some(path) = state_file() else {
        return Ok(change(&mut BootRecord::default()));
    };
    let mut change = Some(change);
    let mut result = None;
    update_file(&path, |state| {
        let mut record = boot_record(state);
        if let Some(change) = change.take() {
            result = Some(change(&mut record));
        }
        set_boot_record(state, &record);
    })?;
    Ok(result.expect("the change ran"))
}

/// The count of the fullscreen offer's impressions in the global state file.
const OFFER_SEEN: &str = "fullscreenUpsellSeenCount";

/// Changes `fullscreenUpsellSeenCount` to what `change` makes of it (0 when it is missing); a
/// count that `change` leaves as it is is not written.
pub fn change_offer_seen(change: impl FnOnce(u64) -> u64) -> io::Result<()> {
    if let Some(path) = state_file() {
        update_file(&path, |state| {
            let seen = state.get(OFFER_SEEN).and_then(Value::as_u64);
            let next = change(seen.unwrap_or(0));
            if Some(next) != seen {
                state.insert(OFFER_SEEN.into(), json!(next));
            }
        })?;
    }
    Ok(())
}

/// How many launches showed each startup notice that a launch shows a few times at most.
const NOTICES_SEEN: &str = "seenNotifications";

/// Whether this launch may show the startup notice `id`, which launches show `limit` times at
/// most: when the global state file counts fewer impressions of it, it counts this one too
/// (chunk-7efwbsvy.js, `NYe`: `seenNotifications`). Without a profile location the notice
/// shows and nothing is counted.
pub fn take_impression(id: &str, limit: u64) -> io::Result<bool> {
    let Some(path) = state_file() else {
        return Ok(true);
    };
    let mut shown = false;
    update_file(&path, |state| {
        let seen = state
            .get(NOTICES_SEEN)
            .and_then(|seen| seen.get(id))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        if seen < limit {
            shown = true;
            let counts = state
                .entry(NOTICES_SEEN)
                .or_insert_with(|| Value::Object(Map::new()));
            if !counts.is_object() {
                *counts = Value::Object(Map::new());
            }
            counts[id] = json!(seen + 1);
        }
    })?;
    Ok(shown)
}

fn powerups(state: &Map<String, Value>) -> Vec<String> {
    state
        .get("powerupsUnlocked")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Lesson ids in completion order, including any no longer displayed.
pub fn powerups_unlocked() -> Vec<String> {
    GlobalState::load()
        .map(|global| powerups(&global.state))
        .unwrap_or_default()
}

pub fn unlock_powerup(id: &str, known: &[&str]) -> io::Result<Vec<String>> {
    let path =
        state_file().ok_or_else(|| io::Error::other("No profile directory for .ryuzi.json"))?;
    let mut completed = Vec::new();
    update_object(&path, |state| completed = add_powerup(state, id, known))?;
    Ok(completed)
}

/// Adds `id` to the saved lessons, which keep only the `known` ids, each once.
fn add_powerup(state: &mut Map<String, Value>, id: &str, known: &[&str]) -> Vec<String> {
    let mut completed = Vec::new();
    for item in powerups(state) {
        if known.contains(&item.as_str()) && !completed.contains(&item) {
            completed.push(item);
        }
    }
    if !completed.iter().any(|item| item == id) {
        completed.push(id.to_owned());
        state.insert("powerupsUnlocked".into(), json!(completed));
    }
    completed
}

/// `messageIdleNotifThresholdMs` of the global state file: the milliseconds the shell waits for
/// input after a Turn before it notifies, when it is a whole number.
pub fn idle_notification_threshold() -> Option<u64> {
    GlobalState::load()?
        .state
        .get("messageIdleNotifThresholdMs")
        .and_then(Value::as_u64)
}

/// `copyOnSelect` of the global state file: whether a mouse selection is copied on release,
/// when it is set (fixtures/terminal/mouse-selection-120x40.json).
pub fn copy_on_select() -> Option<bool> {
    GlobalState::load()?
        .state
        .get("copyOnSelect")
        .and_then(Value::as_bool)
}

/// Whether the changes beside the transcript were last left open or closed, as `diffSidebarOpen`
/// of the global state file tells; None for who never did either
/// (fixtures/terminal/diff-sidebar-120x40.json).
pub fn diff_sidebar_open() -> Option<bool> {
    GlobalState::load()?.state.get(DIFF_SIDEBAR)?.as_bool()
}

const DIFF_SIDEBAR: &str = "diffSidebarOpen";

/// Records that the changes beside the transcript were opened or closed.
pub fn record_diff_sidebar(open: bool) -> io::Result<()> {
    if let Some(path) = state_file() {
        update_file(&path, |state| {
            state.insert(DIFF_SIDEBAR.into(), Value::Bool(open));
        })?;
    }
    Ok(())
}

/// Records that a trailing backslash and Enter inserted a newline, as `hasUsedBackslashReturn`.
pub fn record_backslash_return() -> io::Result<()> {
    if let Some(path) = state_file() {
        update_file(&path, |state| {
            state.insert("hasUsedBackslashReturn".into(), Value::Bool(true));
        })?;
    }
    Ok(())
}

/// Records that `/terminal-setup` installed or found the terminal's Shift+Enter key binding, as
/// `shiftEnterKeyBindingInstalled` (fixtures/terminal/terminal-setup-120x40.json).
pub fn record_shift_enter_binding() -> io::Result<()> {
    if let Some(path) = state_file() {
        update_file(&path, |state| {
            state.insert("shiftEnterKeyBindingInstalled".into(), Value::Bool(true));
        })?;
    }
    Ok(())
}

/// The answers to the environment key dialog, each kept as the key's fingerprint, never the key
/// (ADR 0010).
const KEY_RESPONSES: &str = "customApiKeyResponses";

/// The answer given before for the environment key with this fingerprint: `Some(true)` when it
/// was approved, `Some(false)` when it was declined, and `None` when it was never asked about.
pub fn key_response(fingerprint: &str) -> Option<bool> {
    let state = GlobalState::load()?.state;
    let answered = |list: &str| {
        state
            .get(KEY_RESPONSES)
            .and_then(|responses| responses.get(list))
            .and_then(Value::as_array)
            .is_some_and(|prints| prints.iter().any(|print| print == fingerprint))
    };
    match (answered("approved"), answered("rejected")) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}

/// Records the answer for the environment key with this fingerprint.
pub fn record_key_response(fingerprint: &str, approved: bool) -> io::Result<()> {
    let Some(path) = state_file() else {
        return Ok(());
    };
    update_file(&path, |state| {
        if !state.get(KEY_RESPONSES).is_some_and(Value::is_object) {
            state.insert(
                KEY_RESPONSES.into(),
                json!({ "approved": [], "rejected": [] }),
            );
        }
        let responses = state[KEY_RESPONSES].as_object_mut().expect("an object");
        for list in ["approved", "rejected"] {
            if !responses.get(list).is_some_and(Value::is_array) {
                responses.insert(list.into(), json!([]));
            }
        }
        let list = if approved { "approved" } else { "rejected" };
        let prints = responses[list].as_array_mut().expect("an array");
        if !prints.iter().any(|print| print == fingerprint) {
            prints.push(Value::String(fingerprint.to_owned()));
        }
    })?;
    Ok(())
}

const BOOT_PENDING: &str = "fullscreenBootPending";
const BOOT_STRIKES: &str = "fullscreenBootStrikes";
const AUTO_DISABLED: &str = "fullscreenAutoDisabled";

/// The boot record as the state keeps it. Entries it cannot read are left out, and so dropped
/// when the record is written back.
fn boot_record(state: &Map<String, Value>) -> BootRecord {
    let text = |value: &Value, key: &str| Some(value.get(key)?.as_str()?.to_owned());
    let number = |value: &Value, key: &str| value.get(key)?.as_u64();
    let pending = state
        .get(BOOT_PENDING)
        .and_then(Value::as_object)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|(pid, entry)| {
                    Some(Pending {
                        pid: pid.parse().ok().filter(|pid| *pid >= 1)?,
                        started_at: number(entry, "startedAt")?,
                        version: text(entry, "version")?,
                        host: text(entry, "host")?,
                        platform: text(entry, "platform")?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let strikes = state.get(BOOT_STRIKES).and_then(|strikes| {
        Some(Strikes {
            count: u32::try_from(number(strikes, "count")?).ok()?,
            version: text(strikes, "version")?,
        })
    });
    let disabled = state.get(AUTO_DISABLED).and_then(|disabled| {
        Some(Disabled {
            version: text(disabled, "version")?,
            at: number(disabled, "at")?,
            strikes: u32::try_from(number(disabled, "strikes")?).ok()?,
        })
    });
    BootRecord {
        pending,
        strikes,
        disabled,
    }
}

/// Writes `record` into the state: each part under its key, and no key for an empty part. Keys
/// already present keep their place.
fn set_boot_record(state: &mut Map<String, Value>, record: &BootRecord) {
    let pending = record.pending.iter().map(|entry| {
        let value = json!({
            "startedAt": entry.started_at,
            "version": entry.version,
            "host": entry.host,
            "platform": entry.platform,
        });
        (entry.pid.to_string(), value)
    });
    let pending = Value::Object(pending.collect());
    let strikes = record
        .strikes
        .as_ref()
        .map(|strikes| json!({ "count": strikes.count, "version": strikes.version }));
    let disabled = record.disabled.as_ref().map(|disabled| {
        json!({ "version": disabled.version, "at": disabled.at, "strikes": disabled.strikes })
    });
    let parts = [
        (
            BOOT_PENDING,
            (!record.pending.is_empty()).then_some(pending),
        ),
        (BOOT_STRIKES, strikes),
        (AUTO_DISABLED, disabled),
    ];
    for (key, value) in parts {
        match value {
            Some(value) => {
                state.insert(key.into(), value);
            }
            None => {
                state.shift_remove(key);
            }
        }
    }
}

/// Replaces the file at `path` with what `write` writes. The new contents go to a file of their
/// own in the same directory, which then takes the old file's place, so that a write that stops
/// part way leaves the old file whole.
pub(super) fn replace(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let new = path.with_file_name(name);
    let written = File::create(&new).and_then(|mut file| {
        write(&mut file)?;
        file.sync_all()
    });
    let replaced = written.and_then(|()| fs::rename(&new, path));
    if replaced.is_err() {
        let _ = fs::remove_file(&new);
    }
    replaced
}

/// Copies the global state file at `path` to `backups/<its name>.backup.<milliseconds since the
/// epoch>` beside it.
fn back_up(path: &Path) -> io::Result<()> {
    let folder = path.with_file_name("backups");
    fs::create_dir_all(&folder)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".backup.{}", super::process::now_ms()));
    fs::copy(path, folder.join(name)).map(drop)
}

/// The global state file's path, whether or not it exists.
pub fn state_file() -> Option<PathBuf> {
    Some(profile_dir()?.join(".ryuzi.json"))
}

/// The directory that holds the global state file and the history: `RYUZI_CONFIG_DIR` when it is
/// set, and otherwise the home directory.
pub fn profile_dir() -> Option<PathBuf> {
    config_dir().or_else(home_dir)
}

/// The global data directory, which holds the user settings file: `RYUZI_CONFIG_DIR` when it is
/// set, and otherwise `.ryuzi` in the home directory (ADR 0004).
pub fn data_dir() -> Option<PathBuf> {
    config_dir().or_else(|| Some(home_dir()?.join(".ryuzi")))
}

/// Profile secret for scoped Session recipient bindings. A missing key can be generated when
/// persistence is enabled. An unreadable or damaged key leaves the recipient unbound.
pub fn session_binding_key(create: bool) -> Option<[u8; 32]> {
    use ring::rand::{SecureRandom, SystemRandom};
    use std::fs::OpenOptions;

    let root = data_dir()?;
    let path = root.join("session-binding.key");
    let read = || -> io::Result<[u8; 32]> {
        use std::io::Read;

        let mut file = File::open(&path)?;
        let mut key = [0; 32];
        file.read_exact(&mut key)?;
        if file.read(&mut [0])? != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(key)
    };
    match read() {
        Ok(key) => return Some(key),
        Err(error) if create && error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return None,
    }
    fs::create_dir_all(&root).ok()?;
    let mut key = [0; 32];
    SystemRandom::new().fill(&mut key).ok()?;
    let stage = root.join(format!(
        ".{}.session-binding",
        super::history::new_session_id()
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&stage).ok()?;
    let written = file.write_all(&key).and_then(|()| file.sync_all());
    drop(file);
    let published = written.and_then(|()| super::files::publish_new(&stage, &path));
    let _ = fs::remove_file(&stage);
    match published {
        Ok(()) => Some(key),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => read().ok(),
        Err(_) => None,
    }
}

fn config_dir() -> Option<PathBuf> {
    env::var_os("RYUZI_CONFIG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

/// Makes a relative `RYUZI_CONFIG_DIR` the whole path it names from the launch's folder: the
/// process can move to a git worktree later. Called before another thread starts.
pub fn keep_config_dir() {
    let named = config_dir().filter(|dir| dir.is_relative());
    if let Some(Ok(dir)) = named.map(std::path::absolute) {
        env::set_var("RYUZI_CONFIG_DIR", dir);
    }
}

/// The user's home directory: `USERPROFILE` on Windows and `HOME` elsewhere.
pub fn home_dir() -> Option<PathBuf> {
    #[cfg(any(test, feature = "testing"))]
    if super::process::unit_test() {
        return Some(test_home());
    }
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    env::var_os(name)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

/// The home of a unit test: one scratch folder of the test process, emptied when the process
/// first asks for it. No unit test reads or writes the home of the person who runs the tests,
/// nor the profile under it; what a test needs there, it puts there. A test that starts the
/// test program again with `RYUZI_CONFIG_DIR` set keeps the profile it names.
#[cfg(any(test, feature = "testing"))]
fn test_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let home = env::temp_dir().join(format!("ryuzi-unit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join(".ryuzi")).expect("scratch home of the unit tests");
        home
    })
    .clone()
}

/// A launch and the service accepting it must agree on the Workspace's trust.
pub fn workspace_trusted(workspace: &Path) -> bool {
    let home = home_dir();
    let root = crate::domain::workspace::TrustRoot::of(
        workspace,
        super::repository::root(workspace),
        home.as_deref(),
    );
    GlobalState::load().is_some_and(|state| root.trusts(workspace, |folder| state.accepted(folder)))
}

/// The folder whose trust record decides print mode in `workspace`, and whether that record
/// trusts it. Print mode reads one trust record: the repository root's, or the Workspace's own.
pub fn print_trust(workspace: &Path) -> (PathBuf, bool) {
    let home = home_dir();
    let root = crate::domain::workspace::TrustRoot::of(
        workspace,
        super::repository::root(workspace),
        home.as_deref(),
    );
    let key = root.print_key(workspace).to_path_buf();
    let trusted = GlobalState::load().is_some_and(|state| state.accepted(&key));
    (key, trusted)
}

/// The key a folder has under `projects`: its absolute path with forward slashes.
pub fn project_key(workspace: &Path) -> String {
    workspace.to_string_lossy().replace('\\', "/")
}

fn trusts(state: &Map<String, Value>, workspace: &Path) -> bool {
    state
        .get("projects")
        .and_then(|projects| projects.get(project_key(workspace)))
        .and_then(|project| project.get("hasTrustDialogAccepted"))
        == Some(&Value::Bool(true))
}

/// The members that keep the answer to the external imports dialog (ADR 0043).
const IMPORTS_APPROVED: &str = "hasAgentsMdExternalIncludesApproved";
const IMPORTS_WARNING_SHOWN: &str = "hasAgentsMdExternalIncludesWarningShown";

/// Whether the `projects` entry of `folder` says the external imports dialog need not be shown:
/// the imports are approved, or the warning was shown.
fn imports_answered(state: &Map<String, Value>, folder: &Path) -> bool {
    let entry = state
        .get("projects")
        .and_then(|projects| projects.get(project_key(folder)));
    [IMPORTS_APPROVED, IMPORTS_WARNING_SHOWN]
        .iter()
        .any(|member| entry.and_then(|entry| entry.get(member)) == Some(&Value::Bool(true)))
}

/// Keeps an answer to the external imports dialog in the `projects` entry of `folder`: whether
/// the imports are approved, and that the warning was shown.
fn add_imports_answer(state: &mut Map<String, Value>, folder: &Path, approved: bool) {
    let entry = project_entry(state, folder);
    entry.insert(IMPORTS_APPROVED.into(), Value::Bool(approved));
    entry.insert(IMPORTS_WARNING_SHOWN.into(), Value::Bool(true));
}

/// Records an answer to the external imports dialog for `folder`, keeping every other key.
pub fn record_external_imports(folder: &Path, approved: bool) -> io::Result<()> {
    let Some(path) = state_file() else {
        return Ok(());
    };
    update_file(&path, |state| add_imports_answer(state, folder, approved))?;
    Ok(())
}

/// Marks this Workspace trusted and keeps every other key.
fn add_trust(state: &mut Map<String, Value>, workspace: &Path) {
    project_entry(state, workspace).insert("hasTrustDialogAccepted".into(), Value::Bool(true));
}

/// The `projects` entry of `folder`, made when it is missing; a `projects` member or an entry
/// that is not an object is replaced by an empty one.
fn project_entry<'a>(
    state: &'a mut Map<String, Value>,
    folder: &Path,
) -> &'a mut Map<String, Value> {
    let projects = state
        .entry("projects")
        .or_insert_with(|| Value::Object(Map::new()));
    if !projects.is_object() {
        *projects = Value::Object(Map::new());
    }
    let project = projects
        .as_object_mut()
        .expect("projects is an object")
        .entry(project_key(folder))
        .or_insert_with(|| Value::Object(Map::new()));
    if !project.is_object() {
        *project = Value::Object(Map::new());
    }
    project
        .as_object_mut()
        .expect("the project entry is an object")
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    #[cfg(test)]
    use std::sync::mpsc;
    #[cfg(test)]
    use std::time::SystemTime;

    use super::*;

    #[cfg(test)]
    fn object(text: &str) -> Map<String, Value> {
        let Value::Object(state) = serde_json::from_str(text).unwrap() else {
            panic!("not an object")
        };
        state
    }

    #[test]
    fn trust_is_read_for_the_exact_workspace() {
        let state =
            object(r#"{"projects": {"D:/w/A": {"hasTrustDialogAccepted": true}, "D:/w/B": {}}}"#);
        assert!(trusts(&state, Path::new(r"D:\w\A")));
        assert!(!trusts(&state, Path::new(r"D:\w\B")));
        assert!(!trusts(&state, Path::new(r"D:\w\A\child")));
        assert!(!trusts(&state, Path::new(r"D:\w")));
    }

    #[test]
    fn recording_trust_keeps_the_rest_of_the_state() {
        let mut state = object(
            r#"{"hasCompletedOnboarding": true, "theme": "auto",
                "projects": {"D:/w/B": {"other": 1}}}"#,
        );
        add_trust(&mut state, Path::new(r"D:\w\A"));
        let expected = object(
            r#"{"hasCompletedOnboarding": true, "theme": "auto",
                "projects": {"D:/w/A": {"hasTrustDialogAccepted": true}, "D:/w/B": {"other": 1}}}"#,
        );
        assert_eq!(state, expected);
    }

    /// chunk-s7715qhf.js `yt` and `W`: the saved ids are read as a set of known lessons, and a
    /// completion writes that set with the new id; a lesson already done writes nothing.
    #[test]
    fn completing_a_powerup_keeps_known_ids_once_in_order() {
        let known = ["modes", "cross-device", "undo"];
        let mut state =
            object(r#"{"powerupsUnlocked": ["modes", "foo", "cross-device", "modes"]}"#);
        assert_eq!(
            add_powerup(&mut state, "undo", &known),
            ["modes", "cross-device", "undo"]
        );
        assert_eq!(
            state,
            object(r#"{"powerupsUnlocked": ["modes", "cross-device", "undo"]}"#)
        );
        let mut done = object(r#"{"powerupsUnlocked": ["undo", "foo"]}"#);
        assert_eq!(add_powerup(&mut done, "undo", &known), ["undo"]);
        assert_eq!(done, object(r#"{"powerupsUnlocked": ["undo", "foo"]}"#));
    }

    #[test]
    fn recording_trust_replaces_entries_that_are_not_objects() {
        let mut state = object(r#"{"projects": []}"#);
        add_trust(&mut state, Path::new(r"D:\w\A"));
        assert!(trusts(&state, Path::new(r"D:\w\A")));
    }

    /// ADR 0043 and fixtures/context/external-imports-dialog-120x40.json's projectEntryAfter: an
    /// answer to the external imports dialog keeps the choice and marks the warning shown, after
    /// the entry's other members; an entry with either member true is not asked again.
    #[test]
    fn the_imports_answer_is_kept_in_the_projects_entry() {
        let folder = Path::new(r"D:\w\A");
        let mut state = object(r#"{"projects": {"D:/w/A": {"hasTrustDialogAccepted": true}}}"#);
        assert!(!imports_answered(&state, folder));
        add_imports_answer(&mut state, folder, false);
        let entry = state["projects"]["D:/w/A"].as_object().unwrap();
        let members: Vec<(&str, &Value)> = entry
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .collect();
        assert_eq!(
            members,
            [
                ("hasTrustDialogAccepted", &Value::Bool(true)),
                ("hasAgentsMdExternalIncludesApproved", &Value::Bool(false)),
                (
                    "hasAgentsMdExternalIncludesWarningShown",
                    &Value::Bool(true)
                ),
            ]
        );
        assert!(imports_answered(&state, folder));
        add_imports_answer(&mut state, folder, true);
        assert_eq!(
            state["projects"]["D:/w/A"]["hasAgentsMdExternalIncludesApproved"],
            Value::Bool(true)
        );
        let approved =
            object(r#"{"projects": {"D:/w/B": {"hasAgentsMdExternalIncludesApproved": true}}}"#);
        assert!(imports_answered(&approved, Path::new(r"D:\w\B")));
        let declined =
            object(r#"{"projects": {"D:/w/B": {"hasAgentsMdExternalIncludesApproved": false}}}"#);
        assert!(!imports_answered(&declined, Path::new(r"D:\w\B")));
        let mut empty = object("{}");
        add_imports_answer(&mut empty, Path::new(r"D:\w\C"), true);
        assert_eq!(
            Value::Object(empty),
            json!({"projects": {"D:/w/C": {
                "hasAgentsMdExternalIncludesApproved": true,
                "hasAgentsMdExternalIncludesWarningShown": true
            }}})
        );
    }

    /// A directory of its own under the test root, removed with its contents when dropped.
    /// The root is `RYUZI_TEST_ROOT` when it is set, and otherwise the temporary directory, as in
    /// `tests/common::test_root`: a root that lies in the home directory, is a drive root or is
    /// below a folder holding a workspace or profile marker fails the test.
    pub struct Scratch(pub PathBuf);

    impl Scratch {
        pub fn new(name: &str) -> Scratch {
            let root = env::var_os("RYUZI_TEST_ROOT").map_or_else(env::temp_dir, PathBuf::from);
            fs::create_dir_all(&root).unwrap_or_else(|error| panic!("create {root:?}: {error}"));
            let root = root.canonicalize().unwrap();
            for name in ["USERPROFILE", "HOME"] {
                let home = env::var_os(name).filter(|home| !home.is_empty());
                if let Some(home) = home.and_then(|home| Path::new(&home).canonicalize().ok()) {
                    assert!(
                        !root.starts_with(&home),
                        "{root:?} lies in the home directory: set RYUZI_TEST_ROOT, TEMP and TMP \
                         outside it"
                    );
                }
            }
            assert!(
                root.parent().is_some(),
                "{root:?} is a drive root: set RYUZI_TEST_ROOT below it"
            );
            for dir in root.ancestors() {
                for marker in ["AGENTS.md", ".ryuzi", ".ryuzi.json", ".git"] {
                    assert!(
                        !dir.join(marker).exists(),
                        "{dir:?} holds {marker}: set RYUZI_TEST_ROOT elsewhere"
                    );
                }
            }
            // `canonicalize` adds the verbatim prefix, as in `test_root`.
            let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
            let dir = root.join(format!("ryuzi-unit-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        #[cfg(test)]
        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn first_run_creates_a_missing_profile_directory() {
        let scratch = Scratch::new("first-profile");
        let path = scratch.0.join("profile").join(".ryuzi.json");
        let mut profile = GlobalState {
            path: path.clone(),
            state: Map::new(),
        };
        profile.start_onboarding().unwrap();
        assert!(GlobalState::read(path).unwrap().state.is_empty());
        assert_eq!(
            fs::read_dir(scratch.0.join("profile/backups"))
                .unwrap()
                .count(),
            1
        );
    }

    #[test]
    fn first_run_takes_the_state_lock_before_creation() {
        let scratch = Scratch::new("first-lock");
        let path = scratch.0.join(".ryuzi.json");
        let lock = scratch.0.join(".ryuzi.json.lock");
        File::create(&lock)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();
        let mut profile = GlobalState {
            path,
            state: Map::new(),
        };
        profile.start_onboarding().unwrap();
        assert!(!lock.exists(), "creation bypassed the stale lock");
    }

    #[test]
    fn a_grant_written_since_launch_is_kept() {
        let scratch = Scratch::new("concurrent-grant");
        let path = scratch.0.join(".ryuzi.json");
        fs::write(&path, "{\n  \"hasCompletedOnboarding\": true\n}\n").unwrap();
        let mut launched = GlobalState::read(path.clone()).unwrap();
        // Another launch accepts the trust dialog in B while this one shows it for A.
        let other = "{\n  \"hasCompletedOnboarding\": true,\n  \"projects\": {\n    \"D:/w/B\": {\n      \"hasTrustDialogAccepted\": true\n    }\n  }\n}\n";
        fs::write(&path, other).unwrap();

        launched.record_trust(Path::new(r"D:\w\A")).unwrap();
        let state = object(&fs::read_to_string(&path).unwrap());
        assert!(trusts(&state, Path::new(r"D:\w\A")));
        assert!(
            trusts(&state, Path::new(r"D:\w\B")),
            "the other grant was lost"
        );
    }

    #[test]
    fn two_grants_whose_read_and_rename_interleave_are_both_kept() {
        let scratch = Scratch::new("interleaved-grants");
        let path = scratch.0.join(".ryuzi.json");
        fs::write(&path, "{\n  \"hasCompletedOnboarding\": true\n}\n").unwrap();
        let mut other = GlobalState::read(path.clone()).unwrap();
        let (done, finished) = mpsc::channel();
        let mut grant_b = None;
        // Grant A has read the file again; grant B runs before A renames its new contents into
        // place. B finishes at once unless A's write holds it back until after the rename.
        update_file(&path, |state| {
            add_trust(state, Path::new(r"D:\w\A"));
            grant_b = Some(thread::spawn(move || {
                let result = other.record_trust(Path::new(r"D:\w\B"));
                let _ = done.send(());
                result
            }));
            let _ = finished.recv_timeout(Duration::from_millis(500));
        })
        .unwrap();
        grant_b.unwrap().join().unwrap().unwrap();

        let state = object(&fs::read_to_string(&path).unwrap());
        assert!(trusts(&state, Path::new(r"D:\w\A")), "grant A was lost");
        assert!(trusts(&state, Path::new(r"D:\w\B")), "grant B was lost");
        assert_eq!(scratch.names(), [".ryuzi.json"]);
    }

    #[test]
    fn both_grants_survive_a_lock_removed_during_creation() {
        // fixtures/terminal/trust-two-workspaces.json, sameMomentGrants: either grant
        // can land first. The second writer must read that grant after taking the lock.
        let scratch = Scratch::new("closing-lock");
        let path = scratch.0.join(".ryuzi.json");
        let a = Path::new(r"D:\w\A");
        let b = Path::new(r"D:\w\B");
        for (first, second) in [(a, b), (b, a)] {
            fs::write(&path, r#"{"hasCompletedOnboarding":true}"#).unwrap();
            let mut other = GlobalState::read(path.clone()).unwrap();
            let mut closing = true;
            update(
                &path,
                ObjectFile::Existing,
                |state| {
                    assert!(trusts(state, first));
                    assert!(!trusts(state, second));
                    assert!(scratch.0.join(".ryuzi.json.lock").exists());
                    add_trust(state, second);
                },
                |lock| {
                    if closing {
                        closing = false;
                        other.record_trust(first)?;
                        // Windows refused creation during deletion. By the metadata
                        // check the first writer's lock is gone.
                        return Err(io::ErrorKind::PermissionDenied.into());
                    }
                    File::create_new(lock)
                },
            )
            .unwrap();
            let state = object(&fs::read_to_string(&path).unwrap());
            assert!(trusts(&state, a));
            assert!(trusts(&state, b));
            assert_eq!(state["projects"].as_object().unwrap().len(), 2);
            assert_eq!(scratch.names(), [".ryuzi.json"]);
        }
    }

    #[test]
    fn a_folder_refusing_the_lock_preserves_the_saved_grant() {
        let scratch = Scratch::new("refused-lock");
        let path = scratch.0.join(".ryuzi.json");
        let saved = r#"{"projects":{"D:/w/A":{"hasTrustDialogAccepted":true}}}"#;
        fs::write(&path, saved).unwrap();
        let mut attempts = 0;
        let error = update(
            &path,
            ObjectFile::Existing,
            |_| panic!("no update without the lock"),
            |_| {
                attempts += 1;
                assert!(attempts <= 4, "a refused folder must fail promptly");
                Err(io::ErrorKind::PermissionDenied.into())
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains(&path.display().to_string()));
        assert_eq!(fs::read_to_string(&path).unwrap(), saved);
        assert_eq!(scratch.names(), [".ryuzi.json"]);
    }

    #[test]
    fn a_lock_left_by_a_stopped_launch_is_removed() {
        let scratch = Scratch::new("stale-lock");
        let path = scratch.0.join(".ryuzi.json");
        fs::write(&path, "{\n  \"hasCompletedOnboarding\": true\n}\n").unwrap();
        let lock = File::create(scratch.0.join(".ryuzi.json.lock")).unwrap();
        lock.set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();
        drop(lock);
        let mut launched = GlobalState::read(path.clone()).unwrap();

        launched.record_trust(Path::new(r"D:\w\A")).unwrap();
        let state = object(&fs::read_to_string(&path).unwrap());
        assert!(trusts(&state, Path::new(r"D:\w\A")));
        assert_eq!(scratch.names(), [".ryuzi.json"]);
    }

    #[test]
    fn recording_trust_keeps_the_order_of_every_key() {
        let scratch = Scratch::new("key-order");
        let path = scratch.0.join(".ryuzi.json");
        let before = "{\n  \"zeta\": 1,\n  \"hasCompletedOnboarding\": true,\n  \"projects\": {\n    \"D:/w/B\": {\n      \"z\": 1,\n      \"a\": 2\n    }\n  },\n  \"alpha\": {\n    \"y\": 1,\n    \"x\": 2\n  }\n}\n";
        fs::write(&path, before).unwrap();
        let mut launched = GlobalState::read(path.clone()).unwrap();

        launched.record_trust(Path::new(r"D:\w\A")).unwrap();
        let after = "{\n  \"zeta\": 1,\n  \"hasCompletedOnboarding\": true,\n  \"projects\": {\n    \"D:/w/B\": {\n      \"z\": 1,\n      \"a\": 2\n    },\n    \"D:/w/A\": {\n      \"hasTrustDialogAccepted\": true\n    }\n  },\n  \"alpha\": {\n    \"y\": 1,\n    \"x\": 2\n  }\n}\n";
        assert_eq!(fs::read_to_string(&path).unwrap(), after);
    }

    #[test]
    fn an_interrupted_write_leaves_the_old_file() {
        let scratch = Scratch::new("interrupted");
        let path = scratch.0.join(".ryuzi.json");
        let old = "{\n  \"hasCompletedOnboarding\": true\n}\n";
        fs::write(&path, old).unwrap();

        let result = replace(&path, |file| {
            file.write_all(b"{\n  \"hasCompleted")?;
            Err(io::Error::other("interrupted"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), old);
        assert_eq!(scratch.names(), [".ryuzi.json"]);
    }

    #[test]
    fn the_boot_record_is_read_and_written_under_its_three_keys() {
        let state = object(
            r#"{"a": 1, "fullscreenBootPending": {
                "12": {"startedAt": 5, "version": "0.1.0", "host": "h", "platform": "windows"},
                "0": {"startedAt": 5, "version": "0.1.0", "host": "h", "platform": "windows"},
                "x": {}, "13": "not an object"},
               "fullscreenBootStrikes": {"count": 1, "version": "0.1.0"}, "z": 2}"#,
        );
        let mut record = boot_record(&state);
        assert_eq!(record.pending.len(), 1);
        assert_eq!(record.pending[0].pid, 12);
        assert_eq!(
            record.strikes.as_ref().map(|strikes| strikes.count),
            Some(1)
        );
        record.disarm(12);
        record.disabled = Some(Disabled {
            version: "0.1.0".into(),
            at: 9,
            strikes: 2,
        });
        let mut written = state.clone();
        set_boot_record(&mut written, &record);
        assert_eq!(
            Value::Object(written).to_string(),
            r#"{"a":1,"z":2,"fullscreenAutoDisabled":{"version":"0.1.0","at":9,"strikes":2}}"#
        );
    }

    #[test]
    fn an_unchanged_state_is_not_written() {
        let scratch = Scratch::new("unchanged");
        let path = scratch.0.join(".ryuzi.json");
        let compact = r#"{"hasUsedBackslashReturn":true,"fullscreenBootStrikes":{"count":1,"version":"0.1.0"}}"#;
        fs::write(&path, compact).unwrap();
        update_file(&path, |state| {
            state.insert("hasUsedBackslashReturn".into(), Value::Bool(true));
            let record = boot_record(state);
            set_boot_record(state, &record);
        })
        .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), compact);
    }

    #[test]
    fn a_failed_write_names_the_file() {
        let scratch = Scratch::new("failed-write");
        let profile = scratch.0.join("profile");
        fs::create_dir(&profile).unwrap();
        let path = profile.join(".ryuzi.json");
        fs::write(&path, "{\"hasCompletedOnboarding\": true}").unwrap();
        let mut launched = GlobalState::read(path.clone()).unwrap();
        fs::remove_dir_all(&profile).unwrap();

        let error = launched.record_trust(Path::new(r"D:\w\A")).unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains(&path.display().to_string()),
            "{message:?} does not name {path:?}"
        );
    }
}
