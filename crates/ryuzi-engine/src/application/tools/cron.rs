//! The Cron tools (F12 R73): CronCreate schedules a prompt for the Session, once or at every
//! match of a cron expression, CronList lists the jobs and CronDelete cancels one; the shell runs
//! a job's prompt as a Turn when its time comes ([`Actions::due_scheduled`]). Names, input
//! members, the job ID, the schedule a person reads, the list and the errors follow
//! fixtures/background/cron-print.json; descriptions and the guidance of a result are Ryuzi's own
//! (ADR 0025, ADR 0079). A durable job is also kept in `.ryuzi/scheduled_tasks.json` (ADR 0005).
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{Actions, Effects, Grant, Report, ToolResult, ToolSpec, ToolUse};
use crate::domain::cron::{self, Zone};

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
                  .ryuzi/scheduled_tasks.json so that it survives a restart; use that only when \
                  the user asks for it to last. To follow output as it happens, use Monitor \
                  instead. The result gives the job's ID, which CronDelete takes to delete it; \
                  CronList gives the list of jobs.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"cron":{"description":"Five fields in local time, minute hour day-of-month month day-of-week: \"*/10 * * * *\" runs every 10 minutes, \"45 16 3 4 *\" on April 3 at 4:45 PM","type":"string"},"prompt":{"description":"What to run as a turn each time the job is due","type":"string"},"recurring":{"description":"true, the default: run at every match until deleted, for 30 days at most. false: run once at the next match, then remove the job","type":"boolean"},"durable":{"description":"true: also save the job in .ryuzi/scheduled_tasks.json, where it survives a restart; the result says Session-only when it could not be saved. false, the default: keep it in this session alone","type":"boolean"}},"required":["cron","prompt"],"additionalProperties":false}"#,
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
                  and those of this session alone, each with its ID, schedule, next run and \
                  prompt.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{},"additionalProperties":false}"#,
};

/// Whether `name` is one of the three Cron tools.
pub fn is_tool(name: &str) -> bool {
    matches!(name, "CronCreate" | "CronDelete" | "CronList")
}

/// Where a durable job is kept, under the workspace (ADR 0005).
const FILE: [&str; 2] = [".ryuzi", "scheduled_tasks.json"];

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
    /// When it runs next, worked out when it was made and each time it ran.
    pub next: Option<f64>,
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
}

/// The Session's jobs, shared by the main conversation, its sub-agents and the shell: each
/// clone of the judgement holds the same jobs.
#[derive(Debug, Clone, Default)]
pub struct Store(Arc<Mutex<Vec<Job>>>);

impl PartialEq for Store {
    /// The jobs are no part of what a call is judged against.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Store {}

impl Store {
    fn jobs(&self) -> MutexGuard<'_, Vec<Job>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Milliseconds since the Unix epoch.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

/// A new job ID: eight lowercase hex digits.
fn new_id() -> String {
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

/// `prompt`'s first line, cut to `room` characters with an ellipsis (chunk-sgwgm3b0.js `zi`).
fn cut(prompt: &str, room: usize) -> String {
    let (line, more) = match prompt.split_once('\n') {
        Some((line, _)) => (line, true),
        None => (prompt, false),
    };
    let count = line.chars().count();
    if more && count < room {
        return format!("{line}…");
    }
    if count <= room {
        return line.to_owned();
    }
    let mut cut = line
        .chars()
        .take(room.saturating_sub(1))
        .collect::<String>();
    cut.push('…');
    cut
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

/// The durable file's tasks in the order the comparator reads them back, or `None` when it
/// holds no list of tasks (chunk-y73b3xje.js `$ts`). A missing or empty file holds none.
fn read_tasks(bytes: Option<Vec<u8>>) -> Option<Vec<Map<String, Value>>> {
    let Some(bytes) = bytes else {
        return Some(Vec::new());
    };
    let text = String::from_utf8(bytes).ok()?;
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    let value: Value = serde_json::from_str(&text).ok()?;
    let tasks = value.get("tasks")?.as_array()?;
    let mut read = Vec::new();
    for task in tasks {
        let Some(task) = task.as_object() else {
            continue;
        };
        let string = |key: &str| task.get(key).and_then(Value::as_str);
        let (Some(_), Some(cron), Some(_), Some(_)) = (
            string("id"),
            string("cron"),
            string("prompt"),
            task.get("createdAt").filter(|at| at.is_number()),
        ) else {
            continue;
        };
        if cron::parse(cron).is_none() {
            continue;
        }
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
        read.push(kept);
    }
    Some(read)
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
    }
}

impl<E: Effects> Actions<E> {
    fn tasks_file(&self) -> Option<PathBuf> {
        let root = self.judged().places.root().map(Path::to_path_buf)?;
        Some(FILE.iter().fold(root, |path, part| path.join(part)))
    }

    /// The durable file's tasks; `None` when it cannot be read as a list of tasks.
    fn durable_tasks(&mut self) -> Option<Vec<Map<String, Value>>> {
        let Some(path) = self.tasks_file() else {
            return Some(Vec::new());
        };
        let bytes = match self.effects.read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return None,
        };
        read_tasks(bytes)
    }

    fn save_tasks(&mut self, tasks: Vec<Map<String, Value>>) -> std::io::Result<()> {
        let path = self.tasks_file().ok_or(std::io::ErrorKind::NotFound)?;
        let tasks = tasks.into_iter().map(Value::Object).collect::<Vec<_>>();
        let mut text = serde_json::to_string_pretty(&json!({ "tasks": tasks }))?;
        text.push('\n');
        self.effects.write(&path, text.as_bytes())
    }

    /// Every job the tools see: the durable file's, then this Session's own.
    fn all_jobs(&mut self) -> Vec<Job> {
        let mut jobs = self
            .durable_tasks()
            .unwrap_or_default()
            .iter()
            .map(job_of)
            .collect::<Vec<_>>();
        let store = self.judged().cron.clone();
        jobs.extend(store.jobs().iter().filter(|job| !job.durable).cloned());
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
                let flags = ["recurring", "durable"];
                if flags
                    .iter()
                    .any(|key| input.get(*key).is_some_and(|value| !value.is_boolean()))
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
                match self.all_jobs().iter().any(|job| job.id == id) {
                    true => Ok(()),
                    false => Err(Some(unknown(id))),
                }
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
        let (text, record) = match call.name.as_str() {
            "CronCreate" => self.create(call),
            "CronDelete" => {
                let id = call.text("id").unwrap_or_default().to_owned();
                self.delete(&id);
                (format!("Cancelled job {id}."), json!({ "id": id }))
            }
            _ => self.list(),
        };
        (
            ToolResult::ran(&call.id, text, None),
            Report::Worktree { grant, record },
        )
    }

    fn create(&mut self, call: &ToolUse) -> (String, Value) {
        let expression = call.text("cron").unwrap_or_default().to_owned();
        let prompt = call.text("prompt").unwrap_or_default().to_owned();
        let recurring = call.input.get("recurring").and_then(Value::as_bool) != Some(false);
        let wanted = call.input.get("durable").and_then(Value::as_bool) == Some(true);
        let mut job = Job {
            id: new_id(),
            cron: expression,
            prompt,
            created_at: now(),
            recurring,
            durable: false,
            last_fired_at: None,
            next: None,
        };
        job.durable = wanted && self.persist(&job);
        let human = cron::human(&job.cron);
        let next = job.runs_at(&self.zone());
        job.next = next;
        let next_run = next
            .map(|at| format!(" Next run: {}.", cron::shown(at, &self.zone())))
            .unwrap_or_default();
        let scope = match job.durable {
            true => "Saved to .ryuzi/scheduled_tasks.json, where it survives a restart.",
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
        (text, record)
    }

    /// Adds `job` to the durable file; whether it was saved.
    fn persist(&mut self, job: &Job) -> bool {
        let Some(mut tasks) = self.durable_tasks() else {
            return false;
        };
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
        tasks.push(task);
        self.save_tasks(tasks).is_ok()
    }

    fn delete(&mut self, id: &str) {
        let store = self.judged().cron.clone();
        store.jobs().retain(|job| job.id != id);
        if let Some(tasks) = self.durable_tasks() {
            let before = tasks.len();
            let left = tasks
                .into_iter()
                .filter(|task| task["id"] != id)
                .collect::<Vec<_>>();
            if left.len() != before {
                let _ = self.save_tasks(left);
            }
        }
    }

    fn list(&mut self) -> (String, Value) {
        let jobs = self.all_jobs();
        let now = now() as f64;
        let mut lines = Vec::new();
        let mut listed = Vec::new();
        for job in &jobs {
            let human = cron::human(&job.cron);
            let next = job.runs_at(&self.zone()).map(|at| at.max(now));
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
        let store = self.judged().cron.clone();
        let jobs = store.jobs();
        jobs.iter().filter_map(|job| job.next).reduce(f64::min)
    }

    /// The next job whose time has come at `now` (milliseconds since the Unix epoch), taken up:
    /// a one-shot job is removed, a recurring one runs again from now, and one past its 30 days
    /// runs this last time and is removed. Only the jobs this Session made run here; a durable
    /// one gone from its file is dropped instead.
    pub fn due_scheduled(&mut self, now: i64) -> Option<Fired> {
        let store = self.judged().cron.clone();
        let due = {
            let jobs = store.jobs();
            jobs.iter()
                .find(|job| job.next.is_some_and(|at| at <= now as f64))
                .cloned()?
        };
        let last = !due.recurring || now >= due.created_at + cron::MAX_AGE_MS;
        if due.durable {
            let tasks = self.durable_tasks().unwrap_or_default();
            if !tasks.iter().any(|task| task["id"] == due.id.as_str()) {
                store.jobs().retain(|job| job.id != due.id);
                return None;
            }
            let tasks = match last {
                true => tasks
                    .into_iter()
                    .filter(|task| task["id"] != due.id.as_str())
                    .collect(),
                false => tasks
                    .into_iter()
                    .map(|mut task| {
                        if task["id"] == due.id.as_str() {
                            task.insert("lastFiredAt".into(), json!(now));
                        }
                        task
                    })
                    .collect(),
            };
            let _ = self.save_tasks(tasks);
        }
        match last {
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
        })
    }
}

/// The rows the shell shows under a Cron call that ran, from its record: CronCreate's
/// `Scheduled {id} ({schedule}, next run 5:25 AM)`, CronList's `No scheduled jobs` or a line per
/// job (fixtures/background/cron-fire-120x40.json, schedule and list), CronDelete's result text
/// (not measured). `zone` gives the local offset.
pub fn shown_rows(name: &str, record: &Value, text: &str, zone: Zone<'_>) -> Vec<String> {
    let clock = |at: &Value| at.as_f64().map(|at| cron::clock_at(at, zone));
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
                        cut(job["prompt"].as_str().unwrap_or_default(), 80)
                    )
                })
                .collect()
        }
        _ => vec![text.to_owned()],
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
    use super::super::{Check, Policy};
    use super::*;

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
        let tasks = read_tasks(Some(file.to_vec())).unwrap();
        assert_eq!(tasks.len(), 1);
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
        assert_eq!(read_tasks(None), Some(Vec::new()));
        assert_eq!(read_tasks(Some(b"  ".to_vec())), Some(Vec::new()));
        assert_eq!(read_tasks(Some(b"[1]".to_vec())), None);
    }
}
