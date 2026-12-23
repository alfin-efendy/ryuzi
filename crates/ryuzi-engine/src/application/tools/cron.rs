//! The Cron tools (F12 R73): CronCreate schedules a prompt for the Session, once or at every
//! match of a cron expression, CronList lists the jobs and CronDelete cancels one; the shell runs
//! a job's prompt as a Turn when its time comes ([`Actions::due_scheduled`]). Names, input
//! members, the job ID, the schedule a person reads, the list and the errors follow
//! fixtures/background/cron-print.json; descriptions and the guidance of a result are Ryuzi's own
//! (ADR 0025, ADR 0079). A durable job is also kept in `.ryuzi/scheduled_tasks.json` (ADR 0005).
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::search::switch;
use super::{Actions, Effects, Grant, Report, ToolResult, ToolSpec, ToolUse};
use crate::domain::cron::{self, Zone};
use crate::domain::permission::{same_path, Ask, Decision, Denial, Kind, Mode, Policy};

pub const CREATE: ToolSpec = ToolSpec {
    name: "CronCreate",
    description: "Schedules a prompt for this session: once, at a time you pin, or again at every \
                  match of a five-field cron expression read in the user's local time (minute, \
                  hour, day of the month, month, day of the week). Recurring is the default; \
                  pass recurring false for a single run, after which the job removes itself. A \
                  recurring job ends after 30 days: say so when you set one up. Jobs run only \
                  while the session is idle, each at a fixed offset from its minute, so tell the \
                  user the next run the result gives rather than the minute you wrote. When the \
                  request is approximate, prefer a minute other than :00 and :30. The job lives \
                  in this session alone unless durable is true, which also saves it in \
                  .ryuzi/scheduled_tasks.json, where it survives a restart: a later session \
                  lists it and can delete it, but only the session that made it runs it. Use \
                  that only when the user asks for the job to be kept, and say so. To follow \
                  output as it happens, use Monitor instead. The result gives the job's ID, \
                  which CronDelete takes to delete it; CronList gives the list of jobs.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"cron":{"description":"Five fields in local time, minute hour day-of-month month day-of-week: \"*/10 * * * *\" runs every 10 minutes, \"45 16 3 4 *\" on April 3 at 4:45 PM","type":"string"},"prompt":{"description":"What to run as a turn each time the job is due","type":"string"},"recurring":{"description":"true, the default: run at every match until deleted, for 30 days at most. false: run once at the next match, then remove the job","type":"boolean"},"durable":{"description":"true: also save the job in .ryuzi/scheduled_tasks.json, where it survives a restart; the call fails when it cannot be saved. false, the default: keep it in this session alone","type":"boolean"}},"required":["cron","prompt"],"additionalProperties":false}"#,
};

pub const DELETE: ToolSpec = ToolSpec {
    name: "CronDelete",
    description: "Cancels a job that CronCreate scheduled, by the ID it returned: takes it out of \
                  this session, and a durable one out of .ryuzi/scheduled_tasks.json as well.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"id":{"description":"The ID CronCreate returned","type":"string"}},"required":["id"],"additionalProperties":false}"#,
};

pub const LIST: ToolSpec = ToolSpec {
    name: "CronList",
    description: "Lists the jobs CronCreate scheduled, those saved in .ryuzi/scheduled_tasks.json \
                  and those of this session alone, each with its ID, schedule, prompt and, when \
                  this session runs it, next run.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{},"additionalProperties":false}"#,
};

/// Whether `name` is one of the three Cron tools.
pub fn is_tool(name: &str) -> bool {
    matches!(name, "CronCreate" | "CronDelete" | "CronList")
}

/// The decision for a Cron call whose check let it through: a rule that asks before the tool runs
/// asks, else it runs, by the mode that lets everything run, by an allow rule, or by the tools'
/// own check. That one's records name the configuration (fixtures/background/cron-print.json,
/// permission), which the Workspace grant stands for.
pub(super) fn decision(policy: &Policy, name: &str) -> Decision {
    let rule = |kind| {
        let mut rules = policy.rules(kind).iter();
        rules
            .find(|(rule, _)| rule.covers(name, None, kind))
            .map(|(_, source)| *source)
    };
    if rule(Kind::Ask).is_some() {
        return match policy.mode {
            Mode::DontAsk => Decision::Deny(Denial::DontAsk),
            _ => Decision::Ask(Ask::Rule),
        };
    }
    Decision::Allow(match rule(Kind::Allow) {
        _ if policy.mode == Mode::BypassPermissions => Grant::Mode,
        Some(source) => Grant::Rule(source),
        None => Grant::Workspace,
    })
}

/// Whether the switch `key` is given and is neither a boolean nor "true" or "false"
/// (chunk-w5hzhzjk.js `q0`).
fn bad_switch(input: &Map<String, Value>, key: &str) -> bool {
    input.contains_key(key) && switch(input, key).is_none()
}

/// How long a due job waits before a file that could not be read is read again: as long as the
/// comparator's scheduler waits between two looks (chunk-9rh1ezv6.js `tn`).
const LOOK_AGAIN_MS: i64 = 1_000;

/// Where a durable job is kept, under the workspace (ADR 0005).
const FILE: [&str; 2] = [".ryuzi", "scheduled_tasks.json"];

/// Held from the read of the durable file to its replacement: the main conversation and its
/// sub-agents, each on a thread of its own, change it one after another.
static FILE_CHANGE: Mutex<()> = Mutex::new(());

fn file_change() -> MutexGuard<'static, ()> {
    FILE_CHANGE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A job: what it runs, when, since when, and whether it is kept on disk too.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: String,
    pub cron: String,
    pub prompt: String,
    pub created_at: i64,
    pub recurring: bool,
    pub durable: bool,
    pub last_fired_at: Option<i64>,
    /// When it runs next in this Session, worked out when it was made and each time it ran;
    /// none for a job of the file that another Session made.
    pub next: Option<f64>,
    /// For a dynamic /loop's wake-up, whether the call that set it marked its tick unchanged
    /// (`noop`); none for a Cron job.
    pub wake_up: Option<bool>,
}

impl Job {
    /// When the job runs next (chunk-y73b3xje.js `Han`).
    fn runs_at(&self, zone: Zone<'_>) -> Option<f64> {
        let from = match self.recurring {
            true => self.last_fired_at.unwrap_or(self.created_at),
            false => self.created_at,
        };
        cron::runs_at(&self.cron, self.recurring, from, &self.id, zone)
    }
}

/// A job whose time came: its prompt and when it ran.
#[derive(Debug, Clone, PartialEq)]
pub struct Fired {
    pub id: String,
    pub prompt: String,
    pub at: i64,
    /// [`Job::wake_up`] of the job.
    pub wake_up: Option<bool>,
}

/// The Session's jobs, shared by the main conversation, its sub-agents and the shell: each
/// clone of the judgement holds the same jobs.
#[derive(Debug, Clone, Default)]
pub struct Store {
    jobs: Arc<Mutex<Vec<Job>>>,
    pub(super) pacing: Arc<Pacing>,
}

/// How the Model last paced a dynamic /loop, for the keepalive.
#[derive(Debug, Default)]
pub(super) struct Pacing {
    /// Set by a ScheduleWakeup call since the last wake-up was taken up.
    pub(super) paced: AtomicBool,
    /// Set once the keepalive has set a fallback wake-up, until the Model calls ScheduleWakeup.
    pub(super) kept: AtomicBool,
}

impl PartialEq for Store {
    /// The jobs are no part of what a call is judged against.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Store {}

impl Store {
    pub(super) fn jobs(&self) -> MutexGuard<'_, Vec<Job>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends the jobs of a Session that another one takes the place of. A durable job, which the
    /// file keeps, goes on running in this process. The next Session's list is a new one, so that
    /// a sub-agent of the Session left that still ends a call adds no job to it.
    pub(super) fn leave_session(&mut self) {
        let mut jobs = self.jobs().clone();
        jobs.retain(|job| job.durable);
        self.jobs = Arc::new(Mutex::new(jobs));
        self.pacing = Arc::default();
    }
}

#[cfg(any(test, feature = "testing"))]
impl super::Judgement {
    /// Puts `job` among the Session's jobs, for a test of when it runs.
    pub fn plant_job(&self, job: Job) {
        self.cron.jobs().push(job);
    }

    /// Makes the pending wake-up of a dynamic loop due, for a test of what it does.
    pub fn due_wake_ups(&self) {
        let mut jobs = self.cron.jobs();
        for job in jobs.iter_mut().filter(|job| job.wake_up.is_some()) {
            job.next = Some(0.0);
        }
    }
}

/// Milliseconds since the Unix epoch.
pub(super) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

/// A new job ID: eight lowercase hex digits.
pub(super) fn new_id() -> String {
    let bits = RandomState::new().hash_one((Instant::now(), SystemTime::now()));
    format!("{:08x}", bits as u32)
}

/// A run time as a record holds it: whole milliseconds as an integer.
fn number(at: f64) -> Value {
    match at.fract() == 0.0 {
        true => json!(at as i64),
        false => json!(at),
    }
}

/// `prompt`'s first line in at most `room` cells, with an ellipsis where something of the prompt
/// is left out (chunk-sgwgm3b0.js `zi` and `Ft`).
fn cut(prompt: &str, room: usize) -> String {
    let (line, more) = match prompt.split_once('\n') {
        Some((line, _)) => (line, true),
        None => (prompt, false),
    };
    if line.width() + usize::from(more) <= room {
        return format!("{line}{}", if more { "…" } else { "" });
    }
    let mut kept = String::new();
    for cluster in line.graphemes(true) {
        if kept.width() + cluster.width() + 1 > room {
            break;
        }
        kept.push_str(cluster);
    }
    kept.push('…');
    kept
}

/// The functional text of each refusal, as the recording quotes it.
fn invalid_expression(cron: &str) -> String {
    format!("Invalid cron expression '{cron}'. Expected 5 fields: M H DoM Mon DoW.")
}

fn no_date(cron: &str) -> String {
    format!("Cron expression '{cron}' does not match any calendar date in the next year.")
}

fn too_many() -> String {
    format!(
        "Too many scheduled jobs (max {}). Cancel one first.",
        cron::MAX_JOBS
    )
}

fn unknown(id: &str) -> String {
    format!("No scheduled job with id '{id}'")
}

/// Why nothing was done with a durable file that holds no list of tasks (chunk-y73b3xje.js `zci`,
/// in Ryuzi's words).
const UNREADABLE: &str = "Could not read .ryuzi/scheduled_tasks.json as a list of tasks, so it \
                          was left as it is. Repair or remove the file, then repeat the call.";

fn unsaved(error: &std::io::Error) -> String {
    format!("Could not save .ryuzi/scheduled_tasks.json, so nothing was changed: {error}")
}

/// What the durable file holds: its tasks, and the entries that are none, which are kept after
/// the tasks when the file is written.
#[derive(Debug, Default, PartialEq)]
struct Saved {
    tasks: Vec<Map<String, Value>>,
    others: Vec<Value>,
}

/// What a durable file's bytes hold, or `None` when they hold no list of tasks
/// (chunk-y73b3xje.js `$ts`). A missing or empty file holds nothing.
fn read_tasks(bytes: Option<Vec<u8>>) -> Option<Saved> {
    let text = String::from_utf8(bytes.unwrap_or_default()).ok()?;
    if text.trim().is_empty() {
        return Some(Saved::default());
    }
    let value: Value = serde_json::from_str(&text).ok()?;
    let mut saved = Saved::default();
    for entry in value.get("tasks")?.as_array()? {
        match read_task(entry) {
            Some(task) => saved.tasks.push(task),
            None => saved.others.push(entry.clone()),
        }
    }
    Some(saved)
}

/// The task an entry of the durable file holds, its members in the order the comparator reads
/// them back.
fn read_task(entry: &Value) -> Option<Map<String, Value>> {
    let task = entry.as_object()?;
    let string = |key: &str| task.get(key).and_then(Value::as_str);
    string("id").and(string("prompt"))?;
    cron::parse(string("cron")?)?;
    task.get("createdAt").filter(|at| at.is_number())?;
    let mut kept = Map::new();
    for key in ["id", "cron", "prompt", "createdAt"] {
        kept.insert(key.into(), task[key].clone());
    }
    if let Some(at) = task.get("lastFiredAt").filter(|at| at.is_number()) {
        kept.insert("lastFiredAt".into(), at.clone());
    }
    for key in ["recurring", "permanent"] {
        if task.get(key).and_then(Value::as_bool) == Some(true) {
            kept.insert(key.into(), json!(true));
        }
    }
    for key in [
        "createdBySessionId",
        "createdByPid",
        "createdByProcStart",
        "createdInProject",
        "createdUnderSignIn",
        "plugin",
        "maxAgeMs",
    ] {
        if let Some(value) = task.get(key) {
            let keep = match key {
                "createdByPid" | "maxAgeMs" => value.is_number(),
                "createdUnderSignIn" => true,
                _ => value.is_string(),
            };
            if keep {
                kept.insert(key.into(), value.clone());
            }
        }
    }
    Some(kept)
}

/// A durable task as a [`Job`].
fn job_of(task: &Map<String, Value>) -> Job {
    Job {
        id: task["id"].as_str().unwrap_or_default().to_owned(),
        cron: task["cron"].as_str().unwrap_or_default().to_owned(),
        prompt: task["prompt"].as_str().unwrap_or_default().to_owned(),
        created_at: task["createdAt"].as_f64().unwrap_or_default() as i64,
        recurring: task.get("recurring") == Some(&json!(true)),
        durable: true,
        last_fired_at: task
            .get("lastFiredAt")
            .and_then(Value::as_f64)
            .map(|at| at as i64),
        next: None,
        wake_up: None,
    }
}

impl<E: Effects> Actions<E> {
    fn tasks_file(&self) -> Option<PathBuf> {
        let root = self.judged().places.root().map(Path::to_path_buf)?;
        Some(FILE.iter().fold(root, |path, part| path.join(part)))
    }

    /// What the durable file holds; `None` when it cannot be read as a list of tasks.
    fn saved(&mut self) -> Option<Saved> {
        let Some(path) = self.tasks_file() else {
            return Some(Saved::default());
        };
        let bytes = match self.effects.read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return None,
        };
        read_tasks(bytes)
    }

    fn save(&mut self, saved: Saved) -> std::io::Result<()> {
        let path = self.tasks_file().ok_or(std::io::ErrorKind::NotFound)?;
        if self.linked(&path) {
            return Err(std::io::Error::other("its path goes through a link"));
        }
        let tasks = saved.tasks.into_iter().map(Value::Object);
        let tasks = tasks.chain(saved.others).collect::<Vec<_>>();
        let mut text = serde_json::to_string_pretty(&json!({ "tasks": tasks }))?;
        text.push('\n');
        self.effects.replace(&path, text.as_bytes())
    }

    /// Whether a link stands in the place of the durable file `path` or of its folder.
    fn linked(&self, path: &Path) -> bool {
        let real = |path: &Path| {
            let resolved = self.effects.resolved(path);
            resolved.unwrap_or_else(|| path.to_path_buf())
        };
        let (Some(folder), Some(root)) = (path.parent(), path.ancestors().nth(FILE.len())) else {
            return true;
        };
        let plain = match self.effects.exists(folder) {
            true => same_path(&real(folder), &real(root).join(FILE[0])),
            false => self.effects.missing_or_regular_file(folder),
        };
        !plain || !self.effects.missing_or_regular_file(path)
    }

    /// Every job the tools see: the durable file's, then this Session's own. A job of the file
    /// has its next run when this Session made it.
    fn all_jobs(&mut self) -> Vec<Job> {
        let saved = self.saved().unwrap_or_default();
        let store = self.judged().cron.clone();
        let own = store.jobs();
        let mut jobs = saved.tasks.iter().map(job_of).collect::<Vec<_>>();
        for job in &mut jobs {
            let made_here = own.iter().find(|own| own.durable && own.id == job.id);
            job.next = made_here.and_then(|own| own.next);
        }
        jobs.extend(own.iter().filter(|job| !job.durable).cloned());
        jobs
    }

    fn zone(&self) -> impl Fn(i64) -> i64 + '_ {
        |at| self.effects.local_offset_ms(at)
    }

    /// Checks a Cron call's input and what it names before any permission decision: the text
    /// it is refused with (chunk-rz4hgjf2.js and chunk-5pzn55q5.js, `validateInput`).
    pub(super) fn cron_check(&mut self, call: &ToolUse) -> Result<(), Option<String>> {
        let input = &call.input;
        match call.name.as_str() {
            "CronCreate" => {
                let (Some(expression), Some(_)) = (call.text("cron"), call.text("prompt")) else {
                    return Err(None);
                };
                if bad_switch(input, "recurring")
                    || bad_switch(input, "durable")
                    || input.keys().any(|key| {
                        !["cron", "prompt", "recurring", "durable"].contains(&key.as_str())
                    })
                {
                    return Err(None);
                }
                if cron::parse(expression).is_none() {
                    return Err(Some(invalid_expression(expression)));
                }
                let zone = self.zone();
                if cron::next(expression, now(), false, &zone).is_none() {
                    return Err(Some(no_date(expression)));
                }
                drop(zone);
                if self.all_jobs().len() >= cron::MAX_JOBS {
                    return Err(Some(too_many()));
                }
                Ok(())
            }
            "CronDelete" => {
                let Some(id) = call.text("id").filter(|_| input.len() == 1) else {
                    return Err(None);
                };
                if self.all_jobs().iter().any(|job| job.id == id) {
                    return Ok(());
                }
                Err(Some(match self.saved() {
                    Some(_) => unknown(id),
                    None => UNREADABLE.into(),
                }))
            }
            _ => match input.is_empty() {
                true => Ok(()),
                false => Err(None),
            },
        }
    }

    /// Runs a Cron call that its check let through, under `grant`: its result, and the record
    /// print mode's stream and the shell take from it.
    pub(super) fn run_cron(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let done = match call.name.as_str() {
            "CronCreate" => self.create(call),
            "CronDelete" => {
                let id = call.text("id").unwrap_or_default();
                self.delete(id)
                    .map(|()| (format!("Cancelled job {id}."), json!({ "id": id })))
            }
            _ => Ok(self.list()),
        };
        let (text, record, failed) = match done {
            Ok((text, record)) => (text, record, None),
            Err(text) => {
                let record = json!(format!("Error: {text}"));
                (text, record, Some(true))
            }
        };
        (
            ToolResult::ran(&call.id, text, failed),
            Report::Worktree { grant, record },
        )
    }

    /// Makes the job `call` asks for: its result's text and record, or why it was not made.
    fn create(&mut self, call: &ToolUse) -> Result<(String, Value), String> {
        let expression = call.text("cron").unwrap_or_default().to_owned();
        let prompt = call.text("prompt").unwrap_or_default().to_owned();
        let recurring = switch(&call.input, "recurring") != Some(false);
        let durable = switch(&call.input, "durable") == Some(true);
        let mut job = Job {
            id: new_id(),
            cron: expression,
            prompt,
            created_at: now(),
            recurring,
            durable,
            last_fired_at: None,
            next: None,
            wake_up: None,
        };
        if durable {
            self.persist(&job)?;
        }
        let human = cron::human(&job.cron);
        let next = job.runs_at(&self.zone());
        job.next = next;
        let next_run = next
            .map(|at| format!(" Next run: {}.", cron::shown(at, &self.zone())))
            .unwrap_or_default();
        let scope = match job.durable {
            true => {
                "Saved to .ryuzi/scheduled_tasks.json, where it survives a restart; only this \
                 session runs it."
            }
            false => "Session-only: nothing is written to disk, and the job ends when Ryuzi exits.",
        };
        let id = job.id.clone();
        let text = match recurring {
            true => format!(
                "Scheduled recurring job {id} ({human}).{next_run} {scope} It ends after {} \
                 days; CronDelete cancels it before then.",
                cron::MAX_AGE_MS / 86_400_000
            ),
            false => format!(
                "Scheduled one-shot task {id} ({human}).{next_run} {scope} It runs once, then \
                 removes itself."
            ),
        };
        let mut record = json!({
            "id": id,
            "humanSchedule": human,
            "recurring": recurring,
            "durable": job.durable,
        });
        if let Some(at) = next {
            record["nextFireAt"] = number(at);
        }
        if recurring {
            record["maxAgeMs"] = json!(cron::MAX_AGE_MS);
        }
        let store = self.judged().cron.clone();
        store.jobs().push(job);
        Ok((text, record))
    }

    /// Adds `job` to the durable file, or says why it could not.
    fn persist(&mut self, job: &Job) -> Result<(), String> {
        let _change = file_change();
        let mut saved = self.saved().ok_or(UNREADABLE)?;
        let mut task = Map::new();
        task.insert("id".into(), json!(job.id));
        task.insert("cron".into(), json!(job.cron));
        task.insert("prompt".into(), json!(job.prompt));
        task.insert("createdAt".into(), json!(job.created_at));
        if job.recurring {
            task.insert("recurring".into(), json!(true));
            task.insert("maxAgeMs".into(), json!(cron::MAX_AGE_MS));
        }
        let session = self.session.as_ref().map(|(id, _)| id.clone());
        task.insert(
            "createdBySessionId".into(),
            json!(session.unwrap_or_default()),
        );
        task.insert("createdByPid".into(), json!(std::process::id()));
        if let Some(started) = self.effects.process_started() {
            task.insert("createdByProcStart".into(), json!(started.to_string()));
        }
        let root = self.judged().places.root().map(Path::to_path_buf);
        let project = root.map(|root| root.display().to_string());
        task.insert(
            "createdInProject".into(),
            json!(project.unwrap_or_default()),
        );
        // Ryuzi signs in to no organization: the comparator's value without one.
        task.insert("createdUnderSignIn".into(), json!("none"));
        saved.tasks.push(task);
        self.save(saved).map_err(|error| unsaved(&error))
    }

    /// Cancels the job `id`, or says why it could not. A job kept in the file is taken out of it
    /// first, so that one that could not be taken out still runs.
    fn delete(&mut self, id: &str) -> Result<(), String> {
        let store = self.judged().cron.clone();
        let session_only = store.jobs().iter().any(|job| job.id == id && !job.durable);
        if !session_only {
            let _change = file_change();
            let mut saved = self.saved().ok_or(UNREADABLE)?;
            let before = saved.tasks.len();
            saved.tasks.retain(|task| task["id"] != id);
            if saved.tasks.len() != before {
                self.save(saved).map_err(|error| unsaved(&error))?;
            }
        }
        store.jobs().retain(|job| job.id != id);
        Ok(())
    }

    fn list(&mut self) -> (String, Value) {
        let jobs = self.all_jobs();
        let now = now() as f64;
        let mut lines = Vec::new();
        let mut listed = Vec::new();
        for job in &jobs {
            let human = cron::human(&job.cron);
            let next = job.next.map(|at| at.max(now));
            let kind = match job.recurring {
                true => " (recurring)",
                false => " (one-shot)",
            };
            let scope = match job.durable {
                true => "",
                false => " [session-only]",
            };
            let when = next
                .map(|at| format!(", next run {}", cron::shown(at, &self.zone())))
                .unwrap_or_default();
            lines.push(format!(
                "{} \u{2014} {human}{kind}{scope}{when}: {}",
                job.id,
                cut(&job.prompt, 80)
            ));
            let mut entry = json!({
                "id": job.id,
                "cron": job.cron,
                "humanSchedule": human,
                "prompt": job.prompt,
            });
            if job.recurring {
                entry["recurring"] = json!(true);
            }
            if !job.durable {
                entry["durable"] = json!(false);
            }
            if let Some(at) = next {
                entry["nextFireAt"] = number(at);
            }
            listed.push(entry);
        }
        let text = match lines.is_empty() {
            true => "No scheduled jobs.".to_owned(),
            false => lines.join("\n"),
        };
        (text, json!({ "jobs": listed }))
    }

    /// When this Session's next job is due, in milliseconds since the Unix epoch.
    pub fn next_scheduled(&self) -> Option<f64> {
        self.next_due(|_| true)
    }

    /// [`Actions::next_scheduled`] among the jobs `among` keeps: none with RYUZI_DISABLE_CRON,
    /// which stops the clock that runs jobs and wake-ups alike (chunk-5dyagwaj.js `FO`).
    pub(super) fn next_due(&self, among: impl Fn(&Job) -> bool) -> Option<f64> {
        if self.judged().no_cron {
            return None;
        }
        let store = self.judged().cron.clone();
        let jobs = store.jobs();
        let among = jobs.iter().filter(|job| among(job));
        among.filter_map(|job| job.next).reduce(f64::min)
    }

    /// The job whose time came first of those due at `now` (milliseconds since the Unix epoch),
    /// taken up: a one-shot job is removed, a recurring one runs again from now, and one past its
    /// 30 days runs this last time and is removed. Only the jobs this Session made run here; a
    /// durable one runs as its file holds it now, one gone from its file is dropped instead, and
    /// one whose file cannot be read is looked at again in a second.
    pub fn due_scheduled(&mut self, now: i64) -> Option<Fired> {
        self.take_due(now, |_| true)
    }

    /// [`Actions::due_scheduled`] among the jobs `among` keeps.
    pub(super) fn take_due(&mut self, now: i64, among: impl Fn(&Job) -> bool) -> Option<Fired> {
        if self.judged().no_cron {
            return None;
        }
        let store = self.judged().cron.clone();
        let mut due = {
            let jobs = store.jobs();
            let due = jobs
                .iter()
                .filter(|job| among(job))
                .filter_map(|job| Some((job.next.filter(|&at| at <= now as f64)?, job)));
            due.min_by(|(a, _), (b, _)| a.total_cmp(b))?.1.clone()
        };
        if due.wake_up.is_some() {
            store.pacing.paced.store(false, Ordering::Relaxed);
        }
        let last = |job: &Job| !job.recurring || now >= job.created_at + cron::MAX_AGE_MS;
        if due.durable {
            let id = due.id.as_str();
            let _change = file_change();
            let Some(mut saved) = self.saved() else {
                if let Some(job) = store.jobs().iter_mut().find(|job| job.id == id) {
                    job.next = Some((now + LOOK_AGAIN_MS) as f64);
                }
                return None;
            };
            let Some(at) = saved.tasks.iter().position(|task| task["id"] == id) else {
                store.jobs().retain(|job| job.id != id);
                return None;
            };
            due = job_of(&saved.tasks[at]);
            match last(&due) {
                true => {
                    saved.tasks.remove(at);
                }
                false => {
                    saved.tasks[at].insert("lastFiredAt".into(), json!(now));
                }
            }
            // The run does not wait for the write: a one-shot job a failed write leaves in the
            // file does not run here again (chunk-9rh1ezv6.js logs the failure and goes on).
            let _ = self.save(saved);
        }
        match last(&due) {
            true => store.jobs().retain(|job| job.id != due.id),
            false => {
                let mut again = due.clone();
                again.last_fired_at = Some(now);
                again.next = again.runs_at(&self.zone());
                if let Some(job) = store.jobs().iter_mut().find(|job| job.id == due.id) {
                    *job = again;
                }
            }
        }
        Some(Fired {
            id: due.id,
            prompt: due.prompt,
            at: now,
            wake_up: due.wake_up,
        })
    }
}

/// The rows the shell shows under a Cron call that ran, from its record: CronCreate's
/// `Scheduled {id} ({schedule}, next run 5:25 AM)`, CronList's `No scheduled jobs` or a line per
/// job (fixtures/background/cron-fire-120x40.json, schedule and list), CronDelete's
/// `Cancelled {id}` (chunk-d6s07s7y.js `iC`, not measured). `now` is the time in milliseconds
/// since the Unix epoch, and `zone` gives the local offset.
pub fn shown_rows(name: &str, record: &Value, now: i64, zone: Zone<'_>) -> Vec<String> {
    let clock = |at: &Value| at.as_f64().map(|at| cron::clock_at(at, now, zone));
    match name {
        "CronCreate" => {
            let next = clock(&record["nextFireAt"])
                .map(|at| format!(", next run {at}"))
                .unwrap_or_default();
            vec![format!(
                "Scheduled {} ({}{next})",
                record["id"].as_str().unwrap_or_default(),
                record["humanSchedule"].as_str().unwrap_or_default()
            )]
        }
        "CronList" => {
            let jobs = record["jobs"].as_array().cloned().unwrap_or_default();
            if jobs.is_empty() {
                return vec!["No scheduled jobs".into()];
            }
            jobs.iter()
                .map(|job| {
                    let kind = match job["recurring"] == json!(true) {
                        true => " (recurring)",
                        false => " (one-shot)",
                    };
                    let scope = match job["durable"] == json!(false) {
                        true => " [session-only]",
                        false => "",
                    };
                    let next = clock(&job["nextFireAt"])
                        .map(|at| format!(", next run {at}"))
                        .unwrap_or_default();
                    format!(
                        "{} {}{kind}{scope}{next}: {}",
                        job["id"].as_str().unwrap_or_default(),
                        job["humanSchedule"].as_str().unwrap_or_default(),
                        cut(job["prompt"].as_str().unwrap_or_default(), 60)
                    )
                })
                .collect()
        }
        _ => vec![format!(
            "Cancelled {}",
            record["id"].as_str().unwrap_or_default()
        )],
    }
}

/// A CronCreate call's title in the shell: its expression and its prompt cut to 60 characters
/// (chunk-rz4hgjf2.js `renderToolUseMessage`); a CronDelete call's ID; nothing for CronList.
pub fn call_title(call: &ToolUse) -> String {
    let inner = match call.name.as_str() {
        "CronCreate" => {
            let expression = call.text("cron").unwrap_or_default();
            match call.text("prompt").filter(|prompt| !prompt.is_empty()) {
                Some(prompt) => format!("{expression}: {}", cut(prompt, 60)),
                None => expression.to_owned(),
            }
        }
        "CronDelete" => call.text("id").unwrap_or_default().to_owned(),
        _ => String::new(),
    };
    match inner.is_empty() {
        true => call.name.clone(),
        false => format!("{}({inner})", call.name),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{call, places, Memory};
    use super::super::Check;
    use super::*;
    use crate::domain::action::Outcome;

    /// The call checked, then run: its result's text and record, or the text it was refused
    /// with.
    fn ran(actions: &mut Actions<&mut Memory>, call: &ToolUse) -> Result<(String, Value), String> {
        match actions.check(call) {
            Check::Run(grant) => match actions.run_cron(call, grant) {
                (result, Report::Worktree { record, .. }) => Ok((result.content, record)),
                (_, other) => panic!("{other:?}"),
            },
            Check::Refuse(result, _) => Err(result.content),
            other => panic!("{other:?}"),
        }
    }

    fn create(n: usize, input: Value) -> ToolUse {
        call(&format!("c{n}"), "CronCreate", &input.to_string())
    }

    fn delete(id: &str) -> ToolUse {
        call("d", "CronDelete", &json!({ "id": id }).to_string())
    }

    fn list() -> ToolUse {
        call("l", "CronList", "{}")
    }

    /// chunk-5pzn55q5.js, `call` and `mapToolResultToToolResultBlockParam`: a job deleted by the
    /// ID its creation returned is cancelled and leaves the list, and a second delete of it is
    /// refused as an unknown ID.
    #[test]
    fn a_job_deleted_by_its_id_leaves_the_list() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let made = create(1, json!({"cron": "*/5 * * * *", "prompt": "Check."}));
        let (_, made) = ran(&mut actions, &made).unwrap();
        let id = made["id"].as_str().unwrap().to_owned();
        let (text, _) = ran(&mut actions, &list()).unwrap();
        let line = format!("{id} \u{2014} Every 5 minutes (recurring) [session-only], next run ");
        assert!(text.starts_with(&line), "{text}");
        assert_eq!(
            ran(&mut actions, &delete(&id)),
            Ok((format!("Cancelled job {id}."), json!({ "id": id })))
        );
        assert_eq!(
            ran(&mut actions, &list()),
            Ok(("No scheduled jobs.".to_owned(), json!({"jobs": []})))
        );
        assert_eq!(
            ran(&mut actions, &delete(&id)),
            Err(format!(
                "<tool_use_error>No scheduled job with id '{id}'</tool_use_error>"
            ))
        );
    }

    /// chunk-rz4hgjf2.js, `F=50`: the 51st job is refused, and deleting one makes room again.
    #[test]
    fn deleting_one_of_fifty_makes_room() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let input = |n: usize| json!({"cron": "*/5 * * * *", "prompt": format!("Job {n}.")});
        let mut ids = Vec::new();
        for n in 1..=50 {
            let (_, record) = ran(&mut actions, &create(n, input(n))).unwrap();
            ids.push(record["id"].as_str().unwrap().to_owned());
        }
        let extra = create(51, input(51));
        assert_eq!(
            ran(&mut actions, &extra),
            Err(
                "<tool_use_error>Too many scheduled jobs (max 50). Cancel one first.\
                 </tool_use_error>"
                    .into()
            )
        );
        ran(&mut actions, &delete(&ids[7])).unwrap();
        assert!(ran(&mut actions, &extra).is_ok());
        assert!(ran(&mut actions, &extra).is_err());
    }

    /// A one-shot job runs once when its time comes and leaves the list; a recurring one runs
    /// at its matches and stays. Nothing runs before its time.
    #[test]
    fn due_jobs_run_once_or_again() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        // Memory's zone is UTC. A whole minute three or more minutes ahead, not :00 or :30.
        let made = now();
        let mut at = (made / 60_000 + 3) * 60_000;
        while (at / 60_000) % 30 == 0 {
            at += 60_000;
        }
        let pinned = cron::pinning(at, &|_| 0);
        let once = json!({"cron": pinned, "prompt": "Once.", "recurring": false});
        ran(&mut actions, &create(1, once)).unwrap();
        let again = json!({"cron": "* * * * *", "prompt": "Again."});
        ran(&mut actions, &create(2, again)).unwrap();
        assert_eq!(actions.due_scheduled(made), None);
        assert_eq!(actions.due_scheduled(at - 1).unwrap().prompt, "Again.");
        assert_eq!(actions.due_scheduled(at - 1), None);
        let fired = actions.due_scheduled(at).unwrap();
        assert_eq!((fired.prompt.as_str(), fired.at), ("Once.", at));
        assert_eq!(actions.due_scheduled(at), None);
        let (text, _) = ran(&mut actions, &list()).unwrap();
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(text.ends_with(": Again."), "{text}");
        assert_eq!(
            actions.due_scheduled(at + 120_000).unwrap().prompt,
            "Again."
        );
    }

    /// Another Session opened in this process ends the jobs of the one left, and a durable one
    /// goes on (chunk-7efwbsvy.js, `Aee(nf()...)` where a conversation is resumed;
    /// chunk-9rh1ezv6.js `_e`). /clear keeps them all: "loops carry over" (chunk-apeq4vjx.js).
    #[test]
    fn a_job_does_not_run_in_the_next_session() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let here = json!({"cron": "19 * * * *", "prompt": "Here."});
        ran(&mut actions, &create(1, here)).unwrap();
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        ran(&mut actions, &create(2, durable)).unwrap();
        let listed = |actions: &mut Actions<&mut Memory>| {
            let (_, record) = ran(actions, &list()).unwrap();
            let jobs = record["jobs"].as_array().unwrap().clone();
            jobs.iter()
                .map(|job| job["prompt"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        actions.clear_session();
        assert_eq!(listed(&mut actions), ["Daily.", "Here."]);
        actions.leave_session();
        assert_eq!(listed(&mut actions), ["Daily."]);
        let at = actions.next_scheduled().unwrap().ceil() as i64;
        assert_eq!(actions.due_scheduled(at).unwrap().prompt, "Daily.");
    }

    /// A recurring job runs until it is 30 days old: the run after that is its last, and it leaves
    /// the Session (chunk-9rh1ezv6.js `an`).
    #[test]
    fn a_recurring_job_ends_after_thirty_days() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.judged().plant_job(Job {
            id: "0123abcd".into(),
            cron: "* * * * *".into(),
            prompt: "Again.".into(),
            created_at: 0,
            recurring: true,
            durable: false,
            last_fired_at: None,
            next: Some(60_000.0),
            wake_up: None,
        });
        for at in [60_000, cron::MAX_AGE_MS - 1] {
            assert_eq!(actions.due_scheduled(at).unwrap().prompt, "Again.");
            assert!(actions.next_scheduled().unwrap() > at as f64);
        }
        let last = cron::MAX_AGE_MS + 60_000;
        assert_eq!(actions.due_scheduled(last).unwrap().prompt, "Again.");
        assert_eq!(actions.next_scheduled(), None);
        assert_eq!(actions.due_scheduled(last + 120_000), None);
    }

    /// Every due job runs, in the order they came due, also where one of them is due again before
    /// the shell is idle: a job of every minute whose Turns take longer than that does not keep
    /// the others from running. The comparator takes up all due jobs in one look
    /// (chunk-9rh1ezv6.js `ke`).
    #[test]
    fn a_frequent_job_does_not_keep_another_from_running() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        for (id, cron, prompt, next) in [
            ("00000000", "* * * * *", "Often.", 360_000.0),
            ("00000001", "7 * * * *", "Hourly.", 400_000.0),
        ] {
            actions.judged().plant_job(Job {
                id: id.into(),
                cron: cron.into(),
                prompt: prompt.into(),
                created_at: 0,
                recurring: true,
                durable: false,
                last_fired_at: None,
                next: Some(next),
                wake_up: None,
            });
        }
        // Each Turn takes 130 seconds from 00:06 on, so the first job is due at every look.
        let mut ran = Vec::new();
        for look in 0..4 {
            ran.extend(actions.due_scheduled(360_000 + look * 130_000));
        }
        let prompts = ran.iter().map(|job| job.prompt.as_str());
        assert_eq!(
            prompts.collect::<Vec<_>>(),
            ["Often.", "Hourly.", "Often.", "Often."]
        );
    }

    /// A sub-agent of a Session left that still ends its call makes its job in the list of that
    /// Session, which runs nothing any more.
    #[test]
    fn a_job_made_for_a_session_left_does_not_run_in_the_next_one() {
        let mut memory = Memory::default();
        let mut other = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let mut child = Actions::new(Policy::default(), places(), &mut other);
        let judgement = actions.judged().clone();
        *child.judged() = judgement;
        let job = json!({"cron": "19 * * * *", "prompt": "Child's."});
        ran(&mut child, &create(1, job.clone())).unwrap();
        assert!(actions.next_scheduled().is_some());
        actions.leave_session();
        ran(&mut child, &create(2, job)).unwrap();
        assert_eq!(actions.next_scheduled(), None);
        let (text, _) = ran(&mut actions, &list()).unwrap();
        assert_eq!(text, "No scheduled jobs.");
    }

    /// A due durable job runs what its file holds at that time, which CronList shows too, not what
    /// it held when the job was made (chunk-9rh1ezv6.js reads a changed file again).
    #[test]
    fn a_due_job_runs_the_prompt_its_file_holds() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        let (_, made) = ran(&mut actions, &create(1, durable)).unwrap();
        let saved = String::from_utf8(actions.effects.read(&file()).unwrap()).unwrap();
        let edited = saved.replace("Daily.", "Edited.");
        let edited = edited.replace("17 8 * * *", "17 9 * * *");
        actions.effects.write(&file(), edited.as_bytes()).unwrap();
        let at = made["nextFireAt"].as_f64().unwrap().ceil() as i64;
        assert_eq!(actions.due_scheduled(at).unwrap().prompt, "Edited.");
        // It ran between 08:17 and 08:47, and runs next between 09:17 and 09:47 of that day.
        let next = actions.next_scheduled().unwrap() - at as f64;
        assert!((1_800_000.0..=5_400_000.0).contains(&next), "{next}");
    }

    /// The durable file is replaced whole, never emptied and written again, so that another
    /// Session that reads it at that moment does not find its own jobs gone: a second name of the
    /// old file still holds the old tasks (chunk-h8q3eefp.js `RN` writes beside the file, then
    /// renames).
    #[test]
    fn the_durable_file_is_replaced_whole() {
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        use crate::domain::permission::Places;
        let scratch = Scratch::new("scheduled-tasks");
        let places = Places {
            working: vec![scratch.0.clone()],
            home: None,
        };
        let (local, _) = Local::for_task_test(&scratch.0);
        let mut actions = Actions::new(Policy::default(), places, local);
        let mut made = |n: usize, prompt: &str| {
            let input = json!({"cron": "17 8 * * *", "prompt": prompt, "durable": true});
            let call = create(n, input);
            let Check::Run(grant) = actions.check(&call) else {
                panic!("not run");
            };
            let (result, _) = actions.run_cron(&call, grant);
            assert_eq!(result.outcome, Outcome::Ran(None), "{}", result.content);
        };
        let prompts = |path: &Path| {
            let file: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let tasks = file["tasks"].as_array().unwrap().clone();
            let prompts = tasks.iter().map(|task| task["prompt"].as_str().unwrap());
            prompts.map(str::to_owned).collect::<Vec<_>>()
        };
        made(1, "One.");
        let folder = scratch.0.join(FILE[0]);
        let old = scratch.0.join("old.json");
        std::fs::hard_link(folder.join(FILE[1]), &old).unwrap();
        made(2, "Two.");
        assert_eq!(prompts(&folder.join(FILE[1])), ["One.", "Two."]);
        assert_eq!(prompts(&old), ["One."]);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    }

    /// The main conversation and its sub-agents run on threads of their own: durable jobs they make
    /// at the same moment are all in the file, and no call fails.
    #[test]
    fn durable_jobs_made_at_the_same_moment_are_all_kept() {
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        use crate::domain::permission::Places;
        let scratch = Scratch::new("scheduled-together");
        let start = std::sync::Barrier::new(4);
        std::thread::scope(|scope| {
            for worker in 0..4 {
                let (root, start) = (&scratch.0, &start);
                scope.spawn(move || {
                    let places = Places {
                        working: vec![root.clone()],
                        home: None,
                    };
                    let (local, _) = Local::for_task_test(root);
                    let mut actions = Actions::new(Policy::default(), places, local);
                    start.wait();
                    for n in 0..10 {
                        let prompt = format!("Job {worker}.{n}.");
                        let input =
                            json!({"cron": "17 8 * * *", "prompt": prompt, "durable": true});
                        let (result, _) = actions.run_cron(&create(n, input), Grant::Workspace);
                        assert_eq!(result.outcome, Outcome::Ran(None), "{}", result.content);
                    }
                });
            }
        });
        let folder = scratch.0.join(FILE[0]);
        let saved = read_tasks(Some(std::fs::read(folder.join(FILE[1])).unwrap())).unwrap();
        assert_eq!((saved.tasks.len(), saved.others.len()), (40, 0));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    }

    /// A durable job is also kept in the workspace's .ryuzi/scheduled_tasks.json, a job without
    /// durable is not, and a delete takes it out of the file.
    #[test]
    fn a_durable_job_is_kept_in_the_workspace_file() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let file = places().working[0]
            .join(".ryuzi")
            .join("scheduled_tasks.json");
        let saved = |actions: &mut Actions<&mut Memory>| {
            let bytes = actions.effects.read(&file).unwrap();
            let value: Value = serde_json::from_slice(&bytes).unwrap();
            value["tasks"].as_array().unwrap().clone()
        };
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        let (text, record) = ran(&mut actions, &create(1, durable)).unwrap();
        assert!(text.contains(".ryuzi/scheduled_tasks.json"), "{text}");
        assert_eq!(record["durable"], json!(true));
        let id = record["id"].as_str().unwrap().to_owned();
        assert_eq!(saved(&mut actions)[0]["id"], json!(id));
        let session = json!({"cron": "19 * * * *", "prompt": "Here."});
        let (text, record) = ran(&mut actions, &create(2, session)).unwrap();
        assert!(text.contains("Session-only"), "{text}");
        assert_eq!(record["durable"], json!(false));
        assert_eq!(saved(&mut actions).len(), 1);
        ran(&mut actions, &delete(&id)).unwrap();
        assert_eq!(saved(&mut actions), Vec::<Value>::new());
    }

    #[test]
    fn a_prompt_is_cut_to_its_first_line() {
        assert_eq!(cut("Check the build.", 80), "Check the build.");
        assert_eq!(cut("one\ntwo", 80), "one…");
        assert_eq!(cut(&"x".repeat(81), 80), format!("{}…", "x".repeat(79)));
        assert_eq!(cut(&"x".repeat(80), 80), "x".repeat(80));
    }

    #[test]
    fn a_run_time_is_an_integer_when_it_is_whole() {
        assert_eq!(number(1_797_891_900_000.0).to_string(), "1797891900000");
        assert_eq!(
            number(1_797_895_003_922.161_4).to_string(),
            "1797895003922.1614"
        );
    }

    /// fixtures/background/cron-print.json, durable: a file job read back keeps the
    /// comparator's order of members.
    #[test]
    fn durable_tasks_are_read_in_the_recorded_order() {
        let file = br#"{"tasks":[{"maxAgeMs":2592000000,"createdUnderSignIn":"none","id":"9065d2e0","cron":"17 8 * * *","prompt":"Daily check.","createdAt":1797891618415,"recurring":true,"createdBySessionId":"s","createdByPid":1,"createdByProcStart":"2","createdInProject":"w"},{"id":"bad","cron":"* *","prompt":"x","createdAt":1}]}"#;
        let Saved { tasks, others } = read_tasks(Some(file.to_vec())).unwrap();
        assert_eq!((tasks.len(), others.len()), (1, 1));
        assert_eq!(
            tasks[0].keys().collect::<Vec<_>>(),
            [
                "id",
                "cron",
                "prompt",
                "createdAt",
                "recurring",
                "createdBySessionId",
                "createdByPid",
                "createdByProcStart",
                "createdInProject",
                "createdUnderSignIn",
                "maxAgeMs"
            ]
        );
        assert_eq!(read_tasks(None), Some(Saved::default()));
        assert_eq!(read_tasks(Some(b"  ".to_vec())), Some(Saved::default()));
        assert_eq!(read_tasks(Some(b"[1]".to_vec())), None);
    }

    /// chunk-w5hzhzjk.js `q0`: a switch may come as the strings "true" and "false".
    #[test]
    fn a_switch_written_as_a_string_is_read() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let input = json!({"cron": "7 * * * *", "prompt": "x", "recurring": "false",
            "durable": "true"});
        let (_, record) = ran(&mut actions, &create(1, input)).unwrap();
        assert_eq!(record["recurring"], json!(false));
        assert_eq!(record["durable"], json!(true));
        for value in [json!("no"), json!(1), json!(null)] {
            let input = json!({"cron": "7 * * * *", "prompt": "x", "recurring": value});
            let refused = ran(&mut actions, &create(2, input)).unwrap_err();
            assert!(refused.contains("InputValidationError"), "{refused}");
        }
    }

    /// A rule that asks before a Cron tool runs asks, also in the mode that lets everything run,
    /// and refuses where nobody is asked; so does a PreToolUse hook's ask, which stands as such a
    /// rule. Without one the call runs, by the mode, the rule or the tool's own check.
    #[test]
    fn a_rule_that_asks_is_asked_before_a_cron_tool_runs() {
        use crate::domain::permission::{Rule, Source};
        let input = json!({"cron": "7 * * * *", "prompt": "x"});
        let checked = |mode, rules: &[Kind]| {
            let mut policy = Policy::default();
            policy.mode = mode;
            for kind in rules {
                let rule = Rule {
                    tool: "CronCreate".into(),
                    content: None,
                };
                policy.add(*kind, rule, Source::Project);
            }
            let mut memory = Memory::default();
            let mut actions = Actions::new(policy, places(), &mut memory);
            actions.check(&create(1, input.clone()))
        };
        for mode in [Mode::Default, Mode::BypassPermissions] {
            match checked(mode, &[Kind::Ask, Kind::Allow]) {
                Check::Ask(question) => assert_eq!(question.ask, Ask::Rule),
                other => panic!("not asked in {mode:?}: {other:?}"),
            }
        }
        assert!(matches!(
            checked(Mode::DontAsk, &[Kind::Ask]),
            Check::ModeDenied(_)
        ));
        for (mode, rules, expected) in [
            (Mode::Default, &[][..], Grant::Workspace),
            (Mode::DontAsk, &[], Grant::Workspace),
            (Mode::Default, &[Kind::Allow], Grant::Rule(Source::Project)),
            (Mode::BypassPermissions, &[], Grant::Mode),
        ] {
            match checked(mode, rules) {
                Check::Run(grant) => assert_eq!(grant, expected, "{mode:?}"),
                other => panic!("{mode:?}: {other:?}"),
            }
        }
    }

    fn file() -> PathBuf {
        places().working[0]
            .join(".ryuzi")
            .join("scheduled_tasks.json")
    }

    /// The call checked, then run where its check let it: the text of the error it ended with.
    fn failed(actions: &mut Actions<&mut Memory>, call: &ToolUse) -> String {
        let Check::Run(grant) = actions.check(call) else {
            panic!("refused");
        };
        let (result, report) = actions.run_cron(call, grant);
        assert_eq!(
            result.outcome,
            Outcome::Ran(Some(true)),
            "{}",
            result.content
        );
        let record = json!(format!("Error: {}", result.content));
        assert_eq!(report, Report::Worktree { grant, record });
        result.content
    }

    /// chunk-y73b3xje.js `NAd` and `Fan`: a file that holds no list of tasks is never written
    /// over. A durable creation and a delete of an ID only the file could hold fail and name it;
    /// a job of the Session alone is still made and deleted.
    #[test]
    fn a_file_that_cannot_be_read_is_left_alone() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.effects.write(&file(), b"{ broken").unwrap();
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        let text = failed(&mut actions, &create(1, durable));
        assert!(
            text.contains(".ryuzi/scheduled_tasks.json") && text.contains("Could not read"),
            "{text}"
        );
        let unknown = ran(&mut actions, &delete("deadbeef")).unwrap_err();
        assert!(unknown.contains("Could not read"), "{unknown}");
        let session = create(2, json!({"cron": "19 * * * *", "prompt": "Here."}));
        let (_, made) = ran(&mut actions, &session).unwrap();
        ran(&mut actions, &delete(made["id"].as_str().unwrap())).unwrap();
        let (text, _) = ran(&mut actions, &list()).unwrap();
        assert_eq!(text, "No scheduled jobs.");
        assert_eq!(actions.effects.read(&file()).unwrap(), b"{ broken");
    }

    /// A durable job whose file cannot be read at its time waits for one that can be, and runs
    /// then; one whose task is gone from the file is dropped.
    #[test]
    fn a_due_job_waits_for_a_file_that_cannot_be_read() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        let (_, made) = ran(&mut actions, &create(1, durable)).unwrap();
        let saved = actions.effects.read(&file()).unwrap();
        let at = made["nextFireAt"].as_f64().unwrap().ceil() as i64;
        actions.effects.write(&file(), b"{ broken").unwrap();
        assert_eq!(actions.due_scheduled(at), None);
        actions.effects.write(&file(), &saved).unwrap();
        assert_eq!(actions.next_scheduled(), Some((at + 1_000) as f64));
        assert_eq!(actions.due_scheduled(at + 1_000).unwrap().prompt, "Daily.");
        let none = json!({"tasks": []}).to_string();
        actions.effects.write(&file(), none.as_bytes()).unwrap();
        assert_eq!(actions.due_scheduled(at + 3 * 86_400_000), None);
        assert_eq!(actions.next_scheduled(), None);
    }

    /// chunk-y73b3xje.js `$ts` and `Bts`: an entry of the file that cannot be read as a task is
    /// kept, after the others, when the file is written.
    #[test]
    fn an_entry_that_is_no_task_stays_in_the_file() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let odd = json!({"id": "11111111", "cron": "61 * * * *", "prompt": "x", "createdAt": 1});
        let bytes = json!({"tasks": [odd, "note"]}).to_string();
        actions.effects.write(&file(), bytes.as_bytes()).unwrap();
        let saved = |actions: &mut Actions<&mut Memory>| {
            let bytes = actions.effects.read(&file()).unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()["tasks"].clone()
        };
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        let (_, made) = ran(&mut actions, &create(1, durable)).unwrap();
        let tasks = saved(&mut actions);
        assert_eq!(tasks[0]["id"], made["id"]);
        assert_eq!(tasks.as_array().unwrap()[1..], [odd.clone(), json!("note")]);
        ran(&mut actions, &delete(made["id"].as_str().unwrap())).unwrap();
        assert_eq!(saved(&mut actions), json!([odd, "note"]));
    }

    /// A file that cannot be written: the creation and the delete say so, and nothing changes.
    #[test]
    fn a_file_that_cannot_be_written_fails_the_call() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        let (_, made) = ran(&mut actions, &create(1, durable.clone())).unwrap();
        actions.effects.unwritable.push(file());
        let cancel = delete(made["id"].as_str().unwrap());
        for call in [&create(2, durable), &cancel] {
            let text = failed(&mut actions, call);
            assert!(text.contains(".ryuzi/scheduled_tasks.json"), "{text}");
        }
        let (_, listed) = ran(&mut actions, &list()).unwrap();
        assert_eq!(listed["jobs"].as_array().unwrap().len(), 1);
        assert!(actions.next_scheduled().is_some());
        actions.effects.unwritable.clear();
        ran(&mut actions, &cancel).unwrap();
        assert_eq!(actions.next_scheduled(), None);
    }

    /// A link in the place of the file or of its folder is not written through, since no question
    /// is asked before a durable job is saved (chunk-y73b3xje.js `Bts`, chunk-h8q3eefp.js `zbr`).
    #[test]
    fn a_link_is_not_written_through() {
        let folder = file().parent().unwrap().to_path_buf();
        for link in [folder.clone(), file()] {
            let mut memory = Memory::default();
            memory.folders.push(folder.clone());
            memory
                .links
                .push((link.clone(), PathBuf::from(r"D:\elsewhere\place")));
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
            let text = failed(&mut actions, &create(1, durable));
            assert!(text.contains("goes through a link"), "{text}");
            assert!(actions.effects.read(&file()).is_err(), "{}", link.display());
            assert_eq!(actions.next_scheduled(), None);
        }
    }

    /// A job another Session saved is listed without a next run, since this Session does not run
    /// it (chunk-ct7s4x2p.js gives none for a job that will not run here), and can be deleted.
    #[test]
    fn a_job_of_another_session_is_listed_without_a_next_run() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let durable = json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
        let (_, made) = ran(&mut actions, &create(1, durable)).unwrap();
        let id = made["id"].as_str().unwrap().to_owned();
        let saved = actions.effects.read(&file()).unwrap();
        let mut later = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut later);
        actions.effects.write(&file(), &saved).unwrap();
        let (text, record) = ran(&mut actions, &list()).unwrap();
        assert_eq!(
            text,
            format!("{id} \u{2014} Every day at 8:17 AM (recurring): Daily.")
        );
        assert_eq!(record["jobs"][0].get("nextFireAt"), None);
        ran(&mut actions, &delete(&id)).unwrap();
        let (text, _) = ran(&mut actions, &list()).unwrap();
        assert_eq!(text, "No scheduled jobs.");
    }

    /// chunk-sgwgm3b0.js `zi` and `Ft`: the room is counted in cells, and a prompt of more lines
    /// ends with an ellipsis also where its first line fills the room.
    #[test]
    fn a_prompt_is_cut_by_its_cells() {
        let wide = |count: usize| "\u{754c}".repeat(count);
        assert_eq!(cut(&wide(41), 80), format!("{}…", wide(39)));
        assert_eq!(cut(&wide(40), 80), wide(40));
        let line = |count: usize| "x".repeat(count);
        assert_eq!(
            cut(&format!("{}\nmore", line(80)), 80),
            format!("{}…", line(79))
        );
        assert_eq!(
            cut(&format!("{}\nmore", line(79)), 80),
            format!("{}…", line(79))
        );
    }

    /// The shell's rows for a job on another day, a long prompt and a delete
    /// (chunk-d6s07s7y.js `nC`, `aC` and `iC`).
    #[test]
    fn the_shells_rows_follow_the_source() {
        let zone: Zone<'_> = &|_| 7 * 3_600_000;
        let now = 1_797_891_572_714; // Tuesday 2026-12-22 05:19 local
        let tomorrow = 1_797_904_020_000_i64 + 86_400_000; // Wednesday 08:47 local
        let made = json!({"id": "9065d2e0", "humanSchedule": "Every day at 8:17 AM",
            "nextFireAt": tomorrow});
        assert_eq!(
            shown_rows("CronCreate", &made, now, zone),
            ["Scheduled 9065d2e0 (Every day at 8:17 AM, next run Wednesday, Dec 23, 8:47 AM)"]
        );
        let listed = json!({"jobs": [{"id": "9065d2e0", "humanSchedule": "Every minute",
            "prompt": "x".repeat(61), "recurring": true, "durable": false,
            "nextFireAt": now + 60_000}]});
        assert_eq!(
            shown_rows("CronList", &listed, now, zone),
            [format!(
                "9065d2e0 Every minute (recurring) [session-only], next run 5:21 AM: {}…",
                "x".repeat(59)
            )]
        );
        assert_eq!(
            shown_rows("CronDelete", &json!({"id": "9065d2e0"}), now, zone),
            ["Cancelled 9065d2e0"]
        );
    }
}
