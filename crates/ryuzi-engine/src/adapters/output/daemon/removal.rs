//! `rm <id>` on a profile (chunk-yw9syv6a.js `uMe`, by static reading; rm-piped.json): the job's
//! Session is ended first, then its worktree and branch are removed unless something keeps them,
//! then its job folder. The conversation's journal stays.

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{kill, Profile};
use crate::adapters::output::git::worktree::{owner_ended, removal::Recorded};
use crate::adapters::output::process;
use crate::adapters::output::tools::canonical_path;
use crate::domain::background;
use crate::domain::removal::{self, Consent, Kept, Next, Removed, Siblings};

/// How long the ended Session's process is waited for, so that it holds no folder any more.
const ENDING: Duration = Duration::from_secs(5);

/// What `rm <id>` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Rm {
    /// No job's id starts with the text.
    NoMatch,
    /// These jobs' ids all start with the text.
    Ambiguous(Vec<String>),
    /// The end of its Session could not be confirmed, for the service's reason when it gave one.
    Unconfirmed(String, Option<String>),
    /// The job and its worktree are kept.
    Kept {
        short: String,
        path: String,
        reason: Kept,
    },
    /// The job is removed.
    Removed(String, Removed),
    /// The job's folder could not be deleted, for this reason.
    Left(String, String),
}

/// Removes the job whose id starts with `id`, with the consents `consent`. Nothing of the job is
/// deleted until its Session is confirmed to have ended.
pub fn remove(profile: &Profile, id: &str, consent: &Consent) -> Rm {
    let names = profile.job_names();
    let found = background::matching(names.iter().map(String::as_str), id);
    let short = match found.as_slice() {
        [short] => short.clone(),
        [] => return Rm::NoMatch,
        _ => return Rm::Ambiguous(found),
    };
    let sessions = match end(profile, &short) {
        Ok(sessions) => sessions,
        Err(reason) => return Rm::Unconfirmed(short, reason),
    };
    let job = profile.job_record(&short);
    let worktree = job.as_ref().and_then(|job| {
        let path = job["worktreePath"]
            .as_str()
            .filter(|path| !path.is_empty())?;
        Some((job, path.to_owned()))
    });
    let removed = match worktree {
        None => Removed::Job,
        Some((job, path)) => match worktree_of(profile, &short, job, &path, consent, &sessions) {
            Ok(removed) => removed,
            Err(reason) => {
                return Rm::Kept {
                    short,
                    path,
                    reason,
                }
            }
        },
    };
    match fs::remove_dir_all(profile.job(&short)) {
        Ok(()) => Rm::Removed(short, removed),
        Err(error) => Rm::Left(short, error.to_string()),
    }
}

/// Ends the Session of the job `short` (chunk-yw9syv6a.js `Olt`) and returns the ids of its
/// processes: the service ends the worker it holds. Without a service only a settled job that no
/// worker holds is taken as ended. Then no registration of the job may be live.
fn end(profile: &Profile, short: &str) -> Result<Vec<u32>, Option<String>> {
    let of_job = || -> Vec<Value> {
        (profile.live_registrations().into_iter())
            .filter(|record| record["jobId"] == short)
            .collect()
    };
    let sessions: Vec<(u32, Option<u64>)> = (of_job().iter())
        .filter_map(|record| record["pid"].as_u64())
        .filter_map(|pid| u32::try_from(pid).ok())
        .map(|pid| (pid, process::started(pid)))
        .collect();
    match kill(profile, short) {
        Some(answer) if answer["ok"] == true && answer["op"] == "kill" => {}
        Some(answer) if answer["code"] != "ENOJOB" => {
            return Err(answer["error"].as_str().map(str::to_owned))
        }
        Some(_) => {}
        None => {
            let settled = profile
                .job_record(short)
                .is_some_and(|job| background::settled(&job));
            if !settled || profile.roster_workers().contains(short) {
                return Err(None);
            }
        }
    }
    let deadline = Instant::now() + ENDING;
    let running = |(pid, started): &(u32, Option<u64>)| {
        started.is_some() && process::started(*pid) == *started && !process::gone(*pid)
    };
    while sessions.iter().any(running) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    if !of_job().is_empty() {
        return Err(None);
    }
    Ok(sessions.into_iter().map(|(pid, _)| pid).collect())
}

/// Removes the worktree at `path` that the job `job` records, or says what keeps it.
fn worktree_of(
    profile: &Profile,
    short: &str,
    job: &Value,
    path: &str,
    consent: &Consent,
    sessions: &[u32],
) -> Result<Removed, Kept> {
    let by_hand = |why: &str| Kept::Failed {
        why: why.to_owned(),
        next: Next::ByHand,
    };
    let workspace = (job["originCwd"]
        .as_str()
        .filter(|origin| !origin.is_empty()))
    .or_else(|| job["cwd"].as_str())
    .unwrap_or_default();
    let exists = fs::symlink_metadata(path).is_ok();
    if background::worktree(job, workspace).is_none() {
        return match exists {
            true => Err(by_hand(
                "the job's record names a folder that is no worktree of its Workspace",
            )),
            false => Ok(Removed::Job),
        };
    }
    let siblings = claimed(profile, short, path)?;
    let recorded = match Recorded::find(Path::new(workspace), Path::new(path)) {
        Ok(recorded) => recorded,
        Err(_) if !exists => return Ok(Removed::Worktree(path.to_owned())),
        Err(why) => return Err(by_hand(&why)),
    };
    if let Some(reason) = recorded.lock() {
        let owner = removal::lock_pid(reason);
        let ended = |pid| sessions.contains(&pid) || owner_ended(Path::new(path), pid);
        if !owner.is_some_and(ended) {
            return Err(Kept::LiveLock(owner));
        }
    }
    if let Some(session) = occupant(profile, path).filter(|_| exists) {
        return Err(Kept::Occupied(session));
    }
    recorded.remove(job["worktreeBranch"].as_str(), consent, siblings)
}

/// Whether another finished job records the worktree at `path` too, or could; a running one
/// keeps it (`co` and `tr`).
fn claimed(profile: &Profile, short: &str, path: &str) -> Result<Siblings, Kept> {
    let (mut shared, mut unreadable) = (false, false);
    for other in profile.job_names() {
        if other == short || !profile.job(&other).join("state.json").exists() {
            continue;
        }
        let Some(job) = profile.job_record(&other) else {
            unreadable = true;
            continue;
        };
        let same = job["worktreePath"]
            .as_str()
            .is_some_and(|theirs| holds(path, theirs) && holds(theirs, path));
        if same && !background::settled(&job) {
            return Err(Kept::InUse(other));
        }
        shared |= same;
    }
    Ok(match (shared, unreadable) {
        (true, _) => Siblings::Claim,
        (false, true) => Siblings::Unreadable,
        (false, false) => Siblings::None,
    })
}

/// Whether the folder `dir` is `folder` or lies in it, as both are written or with their links
/// followed (`qr`): two records may spell one folder in two ways.
fn holds(folder: &str, dir: &str) -> bool {
    let real = |path: &str| Some(canonical_path(Path::new(path))?.to_str()?.to_owned());
    background::within(folder, dir)
        || (real(folder).zip(real(dir)))
            .is_some_and(|(folder, dir)| background::within(&folder, &dir))
}

/// The live Sessions that work in the folder `path` or below it.
fn working_in(profile: &Profile, path: &str) -> Vec<Value> {
    (profile.live_registrations().into_iter())
        .filter(|record| matches!(record["kind"].as_str(), Some("interactive" | "bg")))
        .filter(|record| {
            let cwd = record["cwd"].as_str();
            cwd.is_some_and(|cwd| holds(path, cwd))
        })
        .collect()
}

/// Whether a live Session of another process works in the folder `path` or below it. One that
/// entered a worktree with `path` has no lock there. Print mode registers no Session.
pub(in crate::adapters::output) fn shared(path: &Path) -> bool {
    let own = std::process::id();
    let sessions = Profile::current().map(|profile| working_in(&profile, &path.to_string_lossy()));
    let mut sessions = sessions.into_iter().flatten();
    sessions.any(|record| record["pid"] != own)
}

/// Whether a live Session, one of this process too, works in the folder `path` or below it. Print
/// mode registers no Session.
pub(in crate::adapters::output) fn occupied(path: &Path) -> bool {
    Profile::current()
        .is_some_and(|profile| !working_in(&profile, &path.to_string_lossy()).is_empty())
}

/// The live Session that works in the folder `path` or below it, as the refusal describes it.
fn occupant(profile: &Profile, path: &str) -> Option<String> {
    (working_in(profile, path).into_iter().next()).map(|record| match record["jobId"].as_str() {
        Some(job) if record["kind"] == "bg" => {
            format!("background session {job}, pid {}", record["pid"])
        }
        _ => format!(
            "pid {}, {}",
            record["pid"],
            record["kind"].as_str().unwrap_or_default()
        ),
    })
}
