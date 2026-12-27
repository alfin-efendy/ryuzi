//! What is kept of a sub-agent the Agent tool launched, on the sub-agent's own thread: its
//! conversation in `subagents/agent-<id>.jsonl` beside the Session's transcript, opened with its
//! prompt, and its metadata beside that, marked finished or stopped by the user once it ends
//! (fixtures/background/nested-agents-120x40.json, expected.files.metadata). A run a message
//! resumed goes on in both (agent-resume-120x40.json, transcript).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::adapters::output::journal::{Entrypoint, OpenError, Writer};
use crate::application::chat::{AgentRoute, AgentTurn, CredentialMask, Outgoing};
use crate::application::driver::launcher::{Keep, Transcript};
use crate::application::driver::{SharedRecorder, TurnLog};
use crate::application::session::Recorder;
use crate::application::tools::agent::{tell_model, Awaited, Launched, OwnWorktree};
use crate::application::tools::{Background, RecordDetail};
use crate::domain::model::ModelRef;
use crate::domain::session::Message;

/// Told the ID of a sub-agent whose end could not be written, and why.
type Failed = Arc<dyn Fn(&str, String) + Send + Sync>;

/// Where a Session's sub-agents are kept.
pub struct Records {
    pub folder: PathBuf,
    /// The Session's working folder, for a sub-agent without a worktree of its own.
    pub cwd: PathBuf,
    pub entrypoint: Entrypoint,
    pub mask: CredentialMask,
    pub failed: Failed,
}

impl Records {
    /// Keeps each sub-agent it is given, on what its requests go out on.
    pub fn keep(self) -> Keep {
        Arc::new(move |task: &Background, outgoing: &Outgoing| {
            let launched = task.launched.as_ref()?;
            let route = outgoing.start_agent(&launched.turn);
            let told = outgoing.told(&route);
            let elsewhere = (told != route.model.id).then_some(told);
            let turn = outgoing.model().id;
            let meta = metadata(
                task,
                launched,
                (&route, elsewhere.as_deref()),
                &turn,
                (&self.mask, self.entrypoint),
            );
            let id = task.task.id.clone();
            let kept = Kept {
                path: self.folder.join(format!("agent-{id}.jsonl")),
                id,
                cwd: self.cwd.clone(),
                entrypoint: self.entrypoint,
                worktree: launched.choices.worktree.clone(),
                prompt: launched.prompt.clone(),
                resumed: launched.resumed.clone(),
                awaited: launched.awaited.clone(),
                meta,
                elsewhere,
                named: launched.choices.named.clone(),
                turn: launched.turn.clone(),
                model: route.model,
                mask: self.mask.clone(),
                failed: self.failed.clone(),
                log: TurnLog::default(),
                journal: None,
                metadata: None,
            };
            Some(Box::new(kept) as Box<dyn Transcript>)
        })
    }
}

/// The metadata of the sub-agent `task`, whose requests go out on the `route` that [`tell_route`]
/// tells where the Session's name the Model ID `turn`: with its depth and, for a nested one, the
/// agent that launched it.
fn metadata(
    task: &Background,
    launched: &Launched,
    (route, elsewhere): (&AgentRoute, Option<&str>),
    turn: &str,
    (mask, entrypoint): (&CredentialMask, Entrypoint),
) -> Value {
    let mut meta = json!({
        "agentType": mask.redact(&launched.kind),
        "isBuiltIn": launched.built_in,
    });
    // A sub-agent that runs within its call never is (subagent-error-print.json).
    if !launched.choices.any && !launched.choices.foreground {
        meta["launchedWithDefaults"] = true.into();
    }
    for (name, value) in [
        ("description", mask.redact(&task.shell.description)),
        ("toolUseId", mask.redact(&task.call)),
    ] {
        meta[name] = value.into();
    }
    if let Some(parent) = &launched.parent {
        meta["parentAgentId"] = mask.redact(parent).into();
    }
    let shape = match launched.choices.foreground {
        true => "foreground",
        false => "background",
    };
    // One that a call of the shell waits for (agent-switch-rows-120x40.json, agentMetadata).
    let interactive = launched.choices.foreground && entrypoint == Entrypoint::Shell;
    for (name, value) in [
        ("spawnDepth", json!(launched.depth)),
        ("requestShape", json!(shape)),
        ("requestNonInteractive", json!(!interactive)),
    ] {
        meta[name] = value;
    }
    let named = launched.choices.named.as_deref();
    tell_route(&mut meta, named, route, elsewhere);
    meta["pickedEffortModel"] = turn.into();
    meta["finished"] = false.into();
    meta
}

/// Says in `meta` that the sub-agent runs on `route`: its Model ([`tell_model`]) and the effort
/// level its requests carry, if any (ADR 0096).
fn tell_route(meta: &mut Value, named: Option<&str>, route: &AgentRoute, elsewhere: Option<&str>) {
    tell_model(meta, named, &route.model, elsewhere);
    match &route.effort {
        Some(effort) => meta["effort"] = json!(effort),
        None => {
            meta.as_object_mut().unwrap().shift_remove("effort");
        }
    }
}

/// One sub-agent's run, on its thread.
struct Kept {
    id: String,
    path: PathBuf,
    cwd: PathBuf,
    entrypoint: Entrypoint,
    worktree: OwnWorktree,
    prompt: String,
    /// What a run a message resumed adds to the conversation before its first request.
    resumed: Option<Vec<Message>>,
    /// The wait of its call, when that waits for it on a thread of its own.
    awaited: Option<Awaited>,
    named: Option<String>,
    /// Its Model with its Provider, when that is another one than the conversation's.
    elsewhere: Option<String>,
    turn: AgentTurn,
    model: ModelRef,
    mask: CredentialMask,
    meta: Value,
    failed: Failed,
    log: TurnLog,
    journal: Option<SharedRecorder>,
    metadata: Option<(std::fs::File, Value)>,
}

/// How long a resumed run waits for the run before it to give up its journal.
const JOURNAL_WAIT: Duration = Duration::from_secs(5);

impl Kept {
    /// Goes on in the journal and the metadata the runs before this one left, with `appended`,
    /// the messages this run adds: the metadata is unfinished again, and no longer says that the
    /// run before it was stopped.
    fn reopen(&mut self, appended: &[Message]) -> Result<(), String> {
        let since = Instant::now();
        let writer = loop {
            match Writer::open(self.path.clone(), &self.cwd, self.entrypoint) {
                Ok((writer, _)) => break writer,
                Err(OpenError::InUse(_)) if since.elapsed() < JOURNAL_WAIT => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(OpenError::InUse(pid)) => {
                    return Err(format!(
                        "process {pid} still writes {}",
                        self.path.display()
                    ))
                }
                Err(OpenError::Io(error)) => return Err(error.to_string()),
            }
        };
        let mut recorder = Recorder::new(Box::new(writer));
        recorder.protect(&self.mask);
        for message in appended {
            recorder.prompt_message(&[], message, &self.model, None)?;
        }
        let file = (std::fs::File::options().read(true).write(true))
            .open(self.path.with_extension("meta.json"))
            .map_err(|e| e.to_string())?;
        let mut meta: Value = serde_json::from_reader(&file).map_err(|e| e.to_string())?;
        if let Some(meta) = meta.as_object_mut() {
            meta.remove("stoppedByUser");
            meta.insert("finished".to_owned(), false.into());
        }
        self.metadata = Some((file, meta));
        self.journal = Some(Arc::new(Mutex::new(recorder)));
        Ok(())
    }
}

impl Transcript for Kept {
    fn open(&mut self) -> Result<(), String> {
        // Its worktree, if it has one, was made by now.
        if let Some(folder) = self.worktree.folder() {
            self.meta["worktreePath"] = folder.to_string_lossy().into();
            self.cwd = folder;
        }
        if let Some(appended) = self.resumed.take().filter(|_| self.path.is_file()) {
            return self.reopen(&appended);
        }
        let writer = Writer::create(self.path.clone(), &self.cwd, self.entrypoint);
        let mut recorder = Recorder::new(Box::new(writer));
        recorder.protect(&self.mask);
        let prompt = Message::User(std::mem::take(&mut self.prompt));
        recorder.prompt_message(&[], &prompt, &self.model, None)?;
        let mut file = std::fs::File::create_new(self.path.with_extension("meta.json"))
            .map_err(|e| e.to_string())?;
        serde_json::to_writer(&mut file, &self.meta).map_err(|e| e.to_string())?;
        self.metadata = Some((file, self.meta.take()));
        self.journal = Some(Arc::new(Mutex::new(recorder)));
        Ok(())
    }

    fn record(
        &mut self,
        message: &Message,
        detail: Option<RecordDetail<'_>>,
    ) -> Result<(), String> {
        self.log.append(self.journal.as_ref(), message, detail)
    }

    fn ended(&mut self, stopped: bool) {
        use std::io::Seek;
        let Some((mut file, mut meta)) = self.metadata.take() else {
            return;
        };
        // A run a message resumed on another Provider went out on something else than the first.
        if let Some(ran) = self.turn.ran() {
            let (named, elsewhere) = (self.named.as_deref(), self.elsewhere.as_deref());
            tell_route(&mut meta, named, &ran, elsewhere);
        }
        let members = meta.as_object_mut().unwrap();
        if self.worktree.folder().is_none() {
            members.shift_remove("worktreePath");
        }
        if stopped {
            members.shift_remove("finished");
            // Not one the Turn whose call waited for it took along
            // (agent-switch-rows-120x40.json, esc).
            let alone = |wait: &Awaited| wait.stopped_by_person() || wait.moved();
            if self.awaited.as_ref().is_none_or(alone) {
                meta["stoppedByUser"] = true.into();
            }
        } else {
            meta["finished"] = true.into();
        }
        let result = file.rewind().and_then(|_| {
            serde_json::to_writer(&mut file, &meta)?;
            let size = file.stream_position()?;
            file.set_len(size)
        });
        if let Err(error) = result {
            (self.failed)(&self.id, error.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a sub-agent's first request went out on takes the place of what was told of it at its
    /// launch; the Model its call named stays as it was written, beside the ID that was sent, while
    /// it names that one. Another Provider's Model is told with its Provider.
    #[test]
    fn a_later_route_replaces_the_one_told_first() {
        let route = |id: &str, effort: Option<&str>| AgentRoute {
            model: ModelRef {
                provider: "anthropic".into(),
                id: id.into(),
            },
            effort: effort.map(str::to_owned),
        };
        let mut meta = json!({});
        tell_route(&mut meta, None, &route("first", Some("low")), None);
        assert_eq!(
            meta,
            json!({"model": "first", "modelNotNamed": true, "effort": "low"})
        );
        tell_route(&mut meta, None, &route("second", None), None);
        assert_eq!(meta, json!({"model": "second", "modelNotNamed": true}));
        let mut meta = json!({});
        let haiku = route("small-haiku", Some("low"));
        tell_route(&mut meta, Some("haiku"), &haiku, None);
        let named = json!({"model": "haiku", "resolvedModel": "small-haiku", "effort": "low"});
        assert_eq!(meta, named);
        let elsewhere = Some("other::small-haiku");
        tell_route(&mut meta, Some("small-haiku"), &haiku, elsewhere);
        assert_eq!(
            meta,
            json!({"model": "other::small-haiku", "effort": "low"})
        );
        tell_route(&mut meta, Some("haiku"), &route("first", Some("low")), None);
        assert_eq!(
            meta,
            json!({"model": "first", "effort": "low", "modelNotNamed": true})
        );
    }
}
