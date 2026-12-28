//! The Workflow tool (F12 R66; ticket 43): an inline workflow script launched as a background
//! Task of the Session, as the comparator launches one (chunk-8d7sd4x9.js, `call`;
//! fixtures/background/workflow-inline-print.json). Its checks come in the reference's stages:
//! the input schema, then validation ([`validation::validate`]), then the permission decision,
//! then compilation at launch ([`validation::compile`]); a failure at any of them starts no run.
//! A run executes on a thread of its own with the workflow globals ([`Globals`]); its end is the
//! prompt of a later Turn, possibly with other completions. The Session's run list
//! holds each run's ID, title and state. TaskStop stops a run by its Task ID ([`Runs::kill`];
//! ticket 59) without waiting for its agents: the run has exited once they ended. Where the
//! client keeps records ([`records`]; ticket 47), a run journals its agent() calls, has their
//! conversations recorded and writes its snapshot when it ends, and the notification of a
//! completed run names the journal.
//!
//! What a launch's result, the notification's notes and the tool's descriptions tell the Model is
//! Ryuzi's own wording (ADR 0025 as amended by ADR 0079); names, the input schema, the status
//! words, the ID forms, the summaries and the first sentences of the errors are the recording's.
//! A `name` runs the custom workflow of that name, a plugin's as `plugin:name`, or a bundled one
//! ([`lookup`]; ticket 45, fixtures/background/workflow-names-print.json), and a script's
//! `workflow(name, args)` runs one as its child, one level deep. A script's agent() calls run
//! agents of the default type on the Session's shared child runner, at most a limit of them at
//! once for each run ([`agents`]; ticket 44), where the client set that runner; elsewhere they
//! fail with an error the script can catch.
//!
//! A `scriptPath` runs the file it names, in the place of a name or a script beside it, and so
//! does `workflow({ scriptPath })` ([`paths`]; ticket 46,
//! fixtures/background/workflow-paths-print.json). The permission decision reads the file, and
//! what it read then is what runs. A launch without a path saves the script it runs as
//! `workflows/scripts/<slug>-<runId>.js` in the Session's folder; either way the launch names the
//! file.
//!
//! `resumeFromRunId` runs an earlier run of the Session again under its ID, in its one entry of
//! the run list; its agent() calls take the results its journal saved ([`resume`]; ticket 54,
//! fixtures/background/workflow-resume-print.json).
//!
//! [`lookup`]: crate::application::workflow::lookup

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Value};

use super::bash::{utf16_len, utf16_prefix};
use super::{monitor, ToolSpec};
use crate::application::chat::CredentialMask;
use crate::application::workflow::globals::{
    AgentCall, Callbacks, ChildScript, Globals, Progress, Reference, Resolution, Wall,
};
use crate::application::workflow::lookup::{Catalog, Definition, Found};
use crate::application::workflow::validation::{self, Origin, Validated};
use crate::application::workflow::{bundled, scripts};
use crate::application::workflow::{
    overlong_script, Answer, Bound, Outcome, Refusal, Runner, Script, Stop, BOUNDS, SCRIPT_BYTES,
};
use crate::domain::action::ToolUse;
use crate::domain::turn::Usage;
use agents::{Agents, Counts};

pub mod agents;
pub(super) mod paths;
pub mod records;
pub mod resume;
pub mod stagger;
pub mod unfinished;
mod watch;

pub(in crate::application) use watch::tells_of_stop;
pub use watch::{is_resume_prompt, Resume, Seen, SeenAgent, SeenPhase, Standing, Watch};

/// The watches of the runs launched that the Session's Client has not taken up yet, in launch
/// order: each is listed before its run starts, so that a question of its agents finds it.
pub type Launched = Arc<Mutex<Vec<Watch>>>;

/// What the review of a Workflow call shows (ticket 53): the script that runs if the call is
/// allowed, and the arguments it runs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    pub script: String,
    pub args: Option<Value>,
}

/// What every Workflow description tells, isolation and the options that narrow an agent with it,
/// before the guidance of the model and effort options.
macro_rules! purpose {
    () => {
        "Runs a workflow script: deterministic JavaScript that coordinates sub-agents. \
                  The run goes on in the background: the call answers at once with a task ID, and \
                  a notification arrives when the run has ended.\n\nUse it only when the user asked \
                  for a workflow or for several agents working together in their own words, or \
                  when a skill or command they started calls for one. A workflow can start many \
                  agents and spend many tokens: when a task would merely profit from one, use the \
                  Agent tool for a single sub-agent, or describe what a workflow would do and ask \
                  first.\n\nPass the script inline in `script`, without writing it to a file \
                  first. It is plain JavaScript, not TypeScript, and it begins with `export const \
                  meta = { name, description, phases }`, a literal with no variables, calls or \
                  interpolation: the workflow's name, a one-line description, and optionally one \
                  phase per phase() call. The body after it calls agent(), parallel(), pipeline() \
                  and phase(), and returns the run's result. `name` runs a saved workflow instead \
                  of a script: do not set it beside a script. `args` reaches the script as its \
                  global `args`, as given: pass a list or an object as JSON, not as a string. \
                  `scriptPath` runs a script file the tool saved before, after you edited it. \
                  `resumeFromRunId` resumes an earlier run of this session by its run ID.\n\nIn \
                  agent(prompt, opts), `opts.isolation` set to 'worktree' gives that agent a git \
                  worktree of its own. Each one costs time and disk space, so ask for it only \
                  where agents change files at the same time and would conflict. A worktree its \
                  agent changed nothing in is removed when the agent ends.\n\nThree more options \
                  narrow an agent. `opts.agentType` runs it as one of the sub-agent types the \
                  Agent tool starts, with that type's instructions and tools: give the type's \
                  exact name. `opts.disallowedTools` lists the tools the agent goes without, each \
                  by its exact name, as in ['Write', 'Edit']. `opts.bashCommandClamp` lists the \
                  only commands its Bash may run, each a Bash permission rule, as in ['Bash(git \
                  diff *)']: every part of a command must match one of them. The clamp allows \
                  nothing by itself, so the session's permission rules still judge a command it \
                  lets through. A call with an unknown type or a malformed list starts no agent \
                  and throws an error the script can catch."
    };
}

/// The guidance of agent()'s model option (chunk-tczzfxcc.js, `opts.model`), in Ryuzi's words.
macro_rules! model_option {
    () => {
        "agent(prompt, opts) takes `opts.model`, the Model that one agent runs on. Most calls \
         need none: such an agent runs on the configured sub-agent Model, or else on this \
         conversation's Model. Name another only with a clear reason to expect better work \
         from it. "
    };
}

/// The guidance of agent()'s effort option (chunk-tczzfxcc.js, `opts.effort`), in Ryuzi's words,
/// with `omitted`, what an agent gets without it.
macro_rules! effort_option {
    ($omitted:literal) => {
        concat!(
            "In agent(prompt, opts), `opts.effort` sets how much that agent reasons: 'low', \
             'medium', 'high', 'xhigh' or 'max'. An agent without it works at ",
            $omitted,
            ". Go lower where the work is routine, such as listing or reformatting; save the top \
             levels for agents that weigh what others found or settle a difficult question."
        )
    };
}

/// Workflow as offered with the guidance of its agent() options: a model choice only where
/// `model_choice`, and an omitted effort as the configured sub-agent default where
/// `subagent_effort` (workflow-model-print.json, the g cases, whose guidance the comparator
/// carries in a skill Ryuzi has not).
pub(super) fn spec(model_choice: bool, subagent_effort: bool) -> ToolSpec {
    let description = match (model_choice, subagent_effort) {
        (true, false) => SPEC.description,
        (true, true) => concat!(
            purpose!(),
            "\n\n",
            model_option!(),
            effort_option!("the configured sub-agent default")
        ),
        (false, false) => concat!(
            purpose!(),
            "\n\n",
            effort_option!("this conversation's effort")
        ),
        (false, true) => concat!(
            purpose!(),
            "\n\n",
            effort_option!("the configured sub-agent default")
        ),
    };
    ToolSpec {
        description,
        ..SPEC
    }
}

/// Workflow: the comparator's name and input schema (workflow-inline-print.json, wf-quick,
/// workflowDefinition: seven optional members, `args` untyped), with Ryuzi's own descriptions.
/// The comparator tells of agent()'s isolation in a skill Ryuzi has not, or here where no skill
/// can be loaded (chunk-tczzfxcc.js `wea`, `opts.isolation`). What it tells of the options that
/// narrow an agent was not recorded: Ryuzi's text gives what [`agents::Narrowing`] checks.
pub const SPEC: ToolSpec = ToolSpec {
    name: "Workflow",
    description: concat!(
        purpose!(),
        "\n\n",
        model_option!(),
        effort_option!("this conversation's effort")
    ),
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"script":{"description":"The workflow script itself: `export const meta = { name, description, phases }` as a plain literal, then the body that calls agent(), parallel(), pipeline() and phase()","type":"string","maxLength":524288},"name":{"description":"The name of a saved workflow to run in place of a script: a built-in one, one from .ryuzi/workflows/, or a plugin's as plugin:name","type":"string"},"description":{"description":"Not used: the description comes from the script's meta","type":"string"},"title":{"description":"Not used: the title comes from the script's meta","type":"string"},"args":{"description":"A value the script reads as its global `args`, as given. Pass a list or an object as JSON, not as a string that holds JSON. Named workflows take their input here"},"scriptPath":{"description":"The path of a workflow script file. Each run saves its script in the session's folder and names the file in its result: edit that file and pass its path here to run it again without sending the whole script. It comes before script and name","type":"string"},"resumeFromRunId":{"description":"The run ID of an earlier run of this session to resume. Its agent() calls give their saved results again up to the first call that failed, changed, moved or never started; that call and every later one run anew. Stop the earlier run first with TaskStop","type":"string","pattern":"^wf_[a-z0-9-]{6,}$"}},"additionalProperties":false}"#,
};

/// What an inline script nobody may approve gets, and the question that approves one: the
/// comparator's words (workflow-inline-print.json, p-none, p-ask and p-named-allow).
pub const REVIEW: &str = "Review dynamic workflow before running";

/// The first line of a compilation failure's result, which callers parse (chunk-8d7sd4x9.js,
/// `mapToolResultToToolResultBlockParam`; v-reserved, v-import and v-await-using).
pub const NOT_LAUNCHED: &str = "Workflow script has a syntax error and was not launched:";

/// The schema's refusal of a call that names no script (v-none) and of a script with a control
/// character an approval cannot show (v-control; chunk-aesextkh.js, `iH`), as the comparator
/// writes them.
const NO_SCRIPT: &str = r#"InputValidationError: [
  {
    "code": "custom",
    "path": [],
    "message": "Must provide script, name, or scriptPath"
  }
]"#;
const HIDDEN_SCRIPT: &str =
    "script contains control characters that would be hidden in the approval dialog";
const INVISIBLE: &str = "contains control or invisible format characters";
const CONTROL: &str = r#"InputValidationError: [
  {
    "code": "custom",
    "path": [
      "script"
    ],
    "message": "script contains control characters that would be hidden in the approval dialog"
  }
]"#;

/// The schema's refusal of a `resumeFromRunId` that is no run ID, as the comparator writes it
/// (workflow-resume-print.json, refusals).
const MALFORMED_RUN: &str = r#"InputValidationError: [
  {
    "origin": "string",
    "code": "invalid_format",
    "format": "regex",
    "pattern": "/^wf_[a-z0-9-]{6,}$/",
    "path": [
      "resumeFromRunId"
    ],
    "message": "Invalid string: must match pattern /^wf_[a-z0-9-]{6,}$/"
  }
]"#;

/// What a script file gets where the client has no file system.
const NO_FILES: &str =
    "Workflow cannot run a script file in this build. Pass the script inline in script.";

/// What a script's agent() calls fail with where no shared child runner is set.
const NO_AGENTS: &str = "agent() cannot start an agent in this build of Ryuzi";

/// A `name` that no workflow has: the comparator's text, with the names there are
/// (chunk-8d7sd4x9.js `z`; workflow-names-print.json, n-repo-trusted and p-unknown-allow).
fn not_found(name: &str, catalog: &Catalog) -> String {
    format!(
        "Workflow \"{name}\" not found. Available: {}",
        catalog.available()
    )
}

/// A named workflow's file with a control character an approval cannot show: the recorded first
/// sentence, then Ryuzi's own words (workflow-names-print.json, n-repo-trusted, code 17).
fn file_control(name: &str) -> String {
    format!(
        "The file of workflow \"{name}\" contains a control character that an approval prompt \
         cannot show. Every byte below a space but a tab and a line feed counts, a carriage return \
         outside a CRLF line end included, and so do DEL and the C1 range: remove it from the \
         file and call Workflow again."
    )
}

/// A script file with a control character an approval cannot show: the recorded first
/// sentence, then Ryuzi's own words (workflow-paths-print.json, refused).
fn path_control(path: &str) -> String {
    format!(
        "Workflow script file {path} contains a control character that an approval prompt cannot \
         show. Every byte below a space but a tab and a line feed counts, a carriage return \
         outside a CRLF line end included, and so do DEL and the C1 range: remove it from the \
         file and call Workflow again."
    )
}

/// Why a run that was stopped did not return, as its snapshot says it
/// (workflow-journal-print.json, killed).
const ABORTED: &str = "Error: Workflow aborted";

/// What a workflow's notification says before its task, in the place of a background command's
/// notice: Ryuzi's own words, as those are.
pub const NOTICE: &str = "A background workflow ended. Ryuzi sent this notice on its own: no \
                          user wrote it, and it neither answers a question nor approves anything.";

/// The most UTF-16 code units of a run's result a notification carries when the task has an
/// output file (chunk-j66yfj5v.js, `Aoa=8000`), and of its summary (`3*xEe`, chunk-441btsp8.js
/// `xEe=1e4`).
const RESULT_UNITS: usize = 8_000;
const SUMMARY_UNITS: usize = 30_000;

/// The members of a Workflow call's input, in the schema's order.
const MEMBERS: [&str; 7] = [
    "script",
    "name",
    "description",
    "title",
    "args",
    "scriptPath",
    "resumeFromRunId",
];

/// A Workflow call's input as the schema takes it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Input {
    script: Option<String>,
    name: Option<String>,
    script_path: Option<String>,
    pub(super) resume: Option<String>,
    /// As given, untyped; `None` without the member.
    args: Option<Value>,
}

/// The input of a Workflow call, or the schema's refusal of it: the comparator's text for a call
/// that names no script and for a script, a name or a path with a character an approval cannot
/// show, `None` for an input the schema refuses in a way no recording words. The legacy `title`
/// and `description` are taken and ignored.
pub(super) fn input(call: &ToolUse) -> Result<Input, Option<String>> {
    let given = &call.input;
    if given.keys().any(|key| !MEMBERS.contains(&key.as_str())) {
        return Err(None);
    }
    let text = |key: &str| match given.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(None),
    };
    let input = Input {
        script: text("script")?,
        name: text("name")?,
        script_path: text("scriptPath")?,
        resume: text("resumeFromRunId")?,
        args: given.get("args").cloned(),
    };
    text("description")?;
    text("title")?;
    if input.script.as_deref().and_then(overlong_script).is_some() {
        return Err(None);
    }
    let mut hidden = Vec::new();
    if input.script.as_deref().is_some_and(hidden_control) {
        hidden.push(("script", HIDDEN_SCRIPT));
    }
    for (member, value) in [("name", &input.name), ("scriptPath", &input.script_path)] {
        if value.as_deref().is_some_and(invisible) {
            hidden.push((member, INVISIBLE));
        }
    }
    if !hidden.is_empty() {
        return Err(Some(refusal(&hidden)));
    }
    if input
        .resume
        .as_deref()
        .is_some_and(|id| !run_id_pattern(id))
    {
        return Err(Some(MALFORMED_RUN.into()));
    }
    let named = |member: &Option<String>| member.as_deref().is_some_and(|text| !text.is_empty());
    if !named(&input.script) && !named(&input.name) && !named(&input.script_path) {
        return Err(Some(NO_SCRIPT.into()));
    }
    Ok(input)
}

/// Whether `text` holds a control character an approval cannot show: C0 but tab and line feed,
/// DEL and C1 (chunk-aesextkh.js, `iH` and `N`).
fn hidden_control(text: &str) -> bool {
    text.chars()
        .any(|c| (c < ' ' && c != '\t' && c != '\n') || ('\u{7f}'..='\u{9f}').contains(&c))
}

/// Whether `text` holds a control or an invisible format character, which a name and a path
/// may not (chunk-wpg1dt0m.js, `Uk`; workflow-paths-print.json, refused).
fn invisible(text: &str) -> bool {
    static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\u{2028}\u{2029}]")
            .expect("a fixed pattern")
    });
    HIDDEN.is_match(text)
}

/// The schema's refusal of the members `issues` names, each with its message, as the comparator
/// writes it.
fn refusal(issues: &[(&str, &str)]) -> String {
    let issues: Vec<Value> = (issues.iter())
        .map(|(member, message)| json!({"code": "custom", "path": [member], "message": message}))
        .collect();
    format!(
        "InputValidationError: {}",
        serde_json::to_string_pretty(&issues).unwrap_or_default()
    )
}

/// `^wf_[a-z0-9-]{6,}$`, the schema's pattern for a run ID.
fn run_id_pattern(id: &str) -> bool {
    id.strip_prefix("wf_").is_some_and(|rest| {
        rest.len() >= 6
            && rest
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// The name a call gives, when it gives one.
fn named(input: &Input) -> Option<&str> {
    input.name.as_deref().filter(|name| !name.is_empty())
}

/// The name whose permission rules decide a call: its `name`, when it gives no script path
/// (chunk-8d7sd4x9.js, `checkPermissions`).
pub(super) fn rule_name(input: &Input) -> Option<&str> {
    named(input).filter(|_| input.script_path.as_deref().is_none_or(str::is_empty))
}

/// The catalog of the bundled workflows, those of `plugins` and the custom ones `found`, in which
/// a script needs to pass validation to replace another.
pub(super) fn catalog(found: Found, plugins: Vec<Definition>, runner: &dyn Runner) -> Catalog {
    let valid = |script: &str| validation::validate(script, Origin::Stored, runner).is_ok();
    Catalog::new(bundled::definitions(), plugins, found, valid)
}

/// The validation stage of an input the schema took (chunk-8d7sd4x9.js, `validateInput`): a
/// `scriptPath` must be one `reader` may read; a run to resume must be one that can be, else
/// `unresumable` says why not; a `name` without a path must name a workflow of `catalog`. The
/// script validated is the inline one, else the one the path's file or the name's holds; it must
/// show no control character and pass ticket 41's checks, an inline one also for the clock. The
/// refusal's text, without its error mark.
pub(super) fn validate(
    input: &Input,
    runner: &dyn Runner,
    catalog: &Catalog,
    reader: Option<&paths::Reader>,
    unresumable: Option<String>,
) -> Result<Validated, String> {
    let path = script_path(input);
    if let Some(path) = path {
        reader.ok_or(NO_FILES)?.check(path)?;
    }
    if let Some(why) = unresumable {
        return Err(why);
    }
    let found = match named(input).filter(|_| path.is_none()) {
        Some(name) => match catalog.find(name) {
            Some(found) => Some(found),
            None => return Err(not_found(name, catalog)),
        },
        None => None,
    };
    let file;
    let (script, origin) = match (path, input.script.as_deref(), found) {
        (Some(_), Some(script), _) if !script.is_empty() => (script, Origin::Inline),
        (Some(path), _, _) => {
            file = reader.ok_or(NO_FILES)?.read(path)?;
            (file.as_str(), Origin::Stored)
        }
        (None, Some(script), _) => (script, Origin::Inline),
        (None, None, Some(found)) => (found.script.as_str(), Origin::Stored),
        (None, None, None) => ("", Origin::Inline),
    };
    if hidden_control(script) {
        if let Some(path) = path {
            return Err(path_control(path));
        }
        if let Some(name) = named(input) {
            return Err(file_control(name));
        }
    }
    validation::validate(script, origin, runner).map_err(|failure| failure.to_string())
}

/// The script of a call's `scriptPath`, read again for its permission decision: what is reviewed
/// and what runs, whatever the file holds afterwards (chunk-8d7sd4x9.js, `checkPermissions`).
/// Its refusal is the decision's.
pub(super) fn review(
    input: &Input,
    reader: Option<&paths::Reader>,
) -> Result<Option<String>, String> {
    let Some(path) = script_path(input) else {
        return Ok(None);
    };
    let script = reader.ok_or(NO_FILES)?.read(path)?;
    match script.is_empty() {
        true => Err(format!("Workflow script file {path} is empty")),
        false => Ok(Some(script)),
    }
}

/// What the check of a Workflow call leaves for its launch: the workflows names are looked up
/// in, what reads script files, the script read from its `scriptPath`, and the credentials a
/// saved script may not hold.
#[derive(Default)]
pub(super) struct Reviewed {
    pub catalog: Catalog,
    pub reader: Option<paths::Reader>,
    pub script: Option<String>,
    /// The script the user edited in the review, which is what runs.
    pub edited: Option<String>,
    pub mask: Option<CredentialMask>,
    /// What the run takes from the journal of the run its call resumes.
    pub resume: Option<resume::Resumed>,
}

impl From<Catalog> for Reviewed {
    fn from(catalog: Catalog) -> Reviewed {
        Reviewed {
            catalog,
            ..Reviewed::default()
        }
    }
}

/// The path a call gives, when it gives one.
fn script_path(input: &Input) -> Option<&str> {
    input.script_path.as_deref().filter(|path| !path.is_empty())
}

/// The script a launch runs: a named workflow's own, even beside an inline script, as the
/// permission decision hands the call its definition's script (workflow-names-print.json,
/// p-mismatch-rule and p-mismatch-whole); else the inline script, as validated.
fn selected(input: &Input, runner: &dyn Runner, catalog: &Catalog) -> Result<Validated, String> {
    match named(input) {
        Some(name) => {
            let found = catalog.find(name).ok_or_else(|| not_found(name, catalog))?;
            validation::validate(&found.script, Origin::Stored, runner)
                .map_err(|failure| failure.to_string())
        }
        None => validate(input, runner, catalog, None, None),
    }
}

/// The state of a run in the Session's run list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running,
    Completed,
    Failed,
    /// Stopped by TaskStop ([`Runs::kill`]), from its row ([`Watch::stop_by_person`]) or by print
    /// mode's wait ceiling ([`Runs::stop_running`]): the reference's `killed`.
    Stopped,
    /// Paused by the person ([`Watch::pause_by_person`]): stopped as well, but for a resume that
    /// goes on after the agents that finished.
    Paused,
}

/// A run of the Session's run list.
#[derive(Debug)]
pub struct Run {
    /// `wf_` and 12 characters.
    pub id: String,
    /// The Task that runs it: `w` and 8 characters.
    pub task: String,
    /// Its meta's title, or else its name.
    pub title: String,
    pub state: State,
    name: String,
    description: String,
    call: String,
    file: PathBuf,
    transcripts: Option<PathBuf>,
    /// The `args` of its call.
    args: Option<Value>,
    /// The script it runs, without the credentials no file may hold.
    script: Arc<str>,
    /// The file of the script it runs: the one its call named, or the copy saved for it.
    script_file: Option<PathBuf>,
    started: Instant,
    stop: Stop,
    /// Set once the run's outcome is decided: by its script's end, or by a stop before it.
    decided: Arc<AtomicBool>,
    /// How and when the run ended, for its [`Watch`].
    end: Arc<OnceLock<(State, Instant)>>,
    /// Set once its script and its agents have ended, for its [`Watch`].
    settled: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The run's agents, where the client set a shared child runner.
    agents: Option<Agents>,
}

impl Run {
    /// Whether the run's script and every agent it started have ended: the script's thread waits
    /// for them before it ends. A stopped run has not exited while one of them still ends.
    pub fn exited(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// The usage of every reply the run's agents got, by the Model ID their calls chose, `None`
    /// for the Turn's Model.
    pub fn usage_by_model(&self) -> Vec<(Option<String>, Usage)> {
        (self.agents.as_ref())
            .map(Agents::usage_by_model)
            .unwrap_or_default()
    }

    /// The calls the run's agents were denied.
    pub fn denials(&self) -> Vec<ToolUse> {
        self.agents
            .as_ref()
            .map(Agents::denials)
            .unwrap_or_default()
    }

    /// What a Client follows the run with.
    fn watch(&self) -> Watch {
        Watch {
            id: self.id.clone(),
            description: self.description.clone(),
            task: self.task.clone(),
            name: self.name.clone(),
            started: self.started,
            ended: self.end.clone(),
            agents: self.agents.clone(),
            call: self.call.clone(),
            script: self.script.clone(),
            args: self.args.is_some(),
            resume: resume_call(self, single, self.args.as_ref()),
            resume_elsewhere: resume_call(self, json_text, self.args.as_ref()),
            stop: self.stop.clone(),
            decided: self.decided.clone(),
            exited: self.settled.clone(),
        }
    }

    /// Whether it has not ended, or ended without its end taken up. One the person stopped or
    /// paused has ended though its `state` does not say so yet: that stop holds no Actions.
    fn running(&self) -> bool {
        let stopped =
            |(state, _): &(State, Instant)| matches!(state, State::Stopped | State::Paused);
        self.state == State::Running && !self.end.get().is_some_and(stopped)
    }

    /// What the notification counts of the run's agents.
    fn counts(&self) -> Counts {
        self.agents.as_ref().map(Agents::counts).unwrap_or_default()
    }

    /// Stops the run's agents that wait or run, and waits for them.
    fn stop_agents(&self) {
        if let Some(agents) = &self.agents {
            agents.stop();
        }
    }
}

/// How a run ended, sent by its thread.
struct Ended {
    /// The run's Task: a resumed run has its earlier run's ID and a Task of its own.
    task: String,
    outcome: Outcome,
    took: Duration,
}

/// The Session's workflow runs, in launch order, and the ends their threads sent.
pub struct Runs {
    list: Vec<Run>,
    /// The runs a resume took out of the list: a client may still count what their agents
    /// spent once it takes up their ends ([`Runs::by_task`]).
    replaced: Vec<Run>,
    sender: Sender<Ended>,
    ends: Receiver<Ended>,
    pub(super) on_end: fn(),
    pub(super) launched: Launched,
    /// Writes the line about a `model` option of agent() that was ignored.
    pub(super) on_ignored_model: fn(&str),
    /// Which prompt prefixes the runs' agents warmed: one table for them all.
    pub(super) warmth: Arc<stagger::Warmth>,
}

impl Default for Runs {
    fn default() -> Self {
        let (sender, ends) = mpsc::channel();
        Runs {
            list: Vec::new(),
            replaced: Vec::new(),
            sender,
            ends,
            on_end: || {},
            launched: Launched::default(),
            on_ignored_model: |_| {},
            warmth: Arc::default(),
        }
    }
}

impl Runs {
    /// The run list.
    pub fn list(&self) -> &[Run] {
        &self.list
    }

    /// The run of the Task `task`, also one a resume took out of the list.
    pub(super) fn by_task(&self, task: &str) -> Option<&Run> {
        let mut runs = self.list.iter().chain(&self.replaced);
        runs.find(|run| run.task == task)
    }

    /// Whether a run has not ended, or ended without its end taken up.
    pub(super) fn running(&self) -> bool {
        self.list.iter().any(Run::running)
    }

    /// Starts `validated` with `args` on a thread of its own, run by `runner`, as the task and run
    /// `run` names; its end goes to [`Runs::ended`].
    fn launch(
        &mut self,
        runner: Arc<dyn Runner + Send + Sync>,
        host: Globals,
        validated: &Validated,
        args: Option<Value>,
        mut run: Run,
    ) -> Result<(), String> {
        let script = Script {
            body: validated.body.clone(),
            args,
        };
        let (stop, sender, task) = (run.stop.clone(), self.sender.clone(), run.task.clone());
        let started = run.started;
        let on_end = self.on_end;
        let agents = run.agents.clone();
        let decided = run.decided.clone();
        let (end, settled) = (run.end.clone(), run.settled.clone());
        let ended = move |outcome| {
            // From here on TaskStop and the run's row find no run to stop.
            let stopped = decided.swap(true, Ordering::SeqCst);
            let took = started.elapsed();
            // An agent the script did not wait for ends with the run, before the end is sent:
            // not once the main conversation takes it up, which may be much later
            // (chunk-j66yfj5v.js `O`, the run's abort as it settles).
            if let Some(agents) = &agents {
                agents.stop();
                snapshot(agents, &outcome, took);
            }
            let state = match outcome {
                Outcome::Returned(_) => State::Completed,
                Outcome::Stopped => State::Stopped,
                _ => State::Failed,
            };
            settled.store(true, Ordering::SeqCst);
            // A run that a stop decided keeps the end its stop gives it.
            let state = if stopped { State::Stopped } else { state };
            let _ = end.set((state, Instant::now()));
            // The Session may have ended: then nobody takes the end up.
            if sender
                .send(Ended {
                    task,
                    outcome,
                    took,
                })
                .is_ok()
            {
                on_end();
            }
        };
        // Held until the run is listed: its agents may ask at once, and one that does not start
        // is never listed.
        let mut launched = lock(&self.launched);
        let thread = runner
            .start(script, Box::new(host), stop, Box::new(ended))
            .map_err(|error| error.to_string())?;
        launched.push(run.watch());
        drop(launched);
        run.thread = Some(thread);
        // One entry for each run ID: a resumed run takes the place of the run it resumes, which
        // has exited (chunk-dy1shxyf.js `o$r`).
        if let Some(at) = self.list.iter().position(|earlier| earlier.id == run.id) {
            self.replaced.push(self.list.remove(at));
        }
        self.list.push(run);
        Ok(())
    }

    /// Why the run `id` of the list cannot be resumed now, when it runs or has not exited
    /// (chunk-8d7sd4x9.js `X`). A run whose script has ended is decided: it no longer runs,
    /// though its end may not be taken up yet.
    fn busy(&self, id: &str) -> Option<String> {
        let run = self.list.iter().find(|run| run.id == id)?;
        match () {
            _ if run.state == State::Running && !run.decided.load(Ordering::SeqCst) => {
                Some(resume::running(id, &run.task))
            }
            _ if !run.exited() => Some(resume::exiting(id, &run.task)),
            _ => None,
        }
    }

    /// Whether TaskStop can stop a run of the Task `task`: one that runs and whose script has not
    /// ended. A run whose script has ended is decided, though its agents may still be ending.
    pub(super) fn stoppable(&self, task: &str) -> bool {
        self.list.iter().any(|run| {
            run.task == task && run.state == State::Running && !run.decided.load(Ordering::SeqCst)
        })
    }

    /// Stops the [`Runs::stoppable`] run of the Task `task` for TaskStop ([`Watch::kill`]). Its
    /// description, or none when there is no such run.
    pub(super) fn kill(&mut self, task: &str) -> Option<String> {
        let mut running = self
            .list
            .iter_mut()
            .filter(|run| run.state == State::Running);
        let run = running.find(|run| run.task == task)?;
        if !run.watch().kill() {
            return None;
        }
        run.state = State::Stopped;
        Some(run.description.clone())
    }

    /// The next run that ended, with how it ended, or none yet. Its state changes in the list. A
    /// stopped run's end is passed over. A run that exited just after the ends were taken up for
    /// its resume is told too, though the resumed run already took its place in the list.
    fn ended(&mut self) -> Option<(&Run, Outcome, Duration)> {
        let ended = loop {
            let ended = self.ends.try_recv().ok()?;
            let mut runs = self.list.iter_mut().chain(&mut self.replaced);
            let run = runs.find(|run| run.task == ended.task)?;
            if run.running() {
                break ended;
            }
            run.state = State::Stopped;
        };
        let mut runs = self.list.iter_mut().chain(&mut self.replaced);
        let run = runs.find(|run| run.task == ended.task)?;
        run.state = match ended.outcome {
            Outcome::Returned(_) => State::Completed,
            _ => State::Failed,
        };
        if let Some(thread) = run.thread.take() {
            let _ = thread.join();
        }
        Some((run, ended.outcome, ended.took))
    }

    /// Stops every run that still runs and waits for its thread: its end is never told.
    pub(super) fn stop(&mut self) {
        for run in &self.list {
            run.stop.stop();
        }
        for run in &self.list {
            run.stop_agents();
        }
        for run in self.list.drain(..) {
            if let Some(thread) = run.thread {
                let _ = thread.join();
            }
        }
        // Even an interrupted run sends an end. No sender can add another after the joins.
        self.ends.try_iter().for_each(drop);
        lock(&self.launched).clear();
    }
}

/// A run [`Runs::stop_running`] stopped: what its task is listed by.
pub(super) struct Stopped {
    pub task: String,
    pub call: String,
    pub file: PathBuf,
    pub description: String,
    pub started: Instant,
}

impl Runs {
    /// Stops the runs that still run, as print mode's wait ceiling does, and waits for their
    /// threads; each keeps its place in the list. Their ends are never told, and their isolated
    /// agents leave their worktrees. The runs stopped, in launch order.
    pub(super) fn stop_running(&mut self) -> Vec<Stopped> {
        let running = |run: &&mut Run| run.state == State::Running;
        for run in self.list.iter_mut().filter(running) {
            // Before the script stops: its end stops the agents too.
            if let Some(agents) = &run.agents {
                agents.leave_worktrees();
            }
            run.stop.stop();
        }
        for run in self.list.iter_mut().filter(running) {
            run.stop_agents();
        }
        let mut stopped = Vec::new();
        for run in self.list.iter_mut().filter(running) {
            if let Some(thread) = run.thread.take() {
                let _ = thread.join();
            }
            run.state = State::Stopped;
            let _ = run.end.set((State::Stopped, Instant::now()));
            stopped.push(Stopped {
                task: run.task.clone(),
                call: run.call.clone(),
                file: run.file.clone(),
                description: run.description.clone(),
                started: run.started,
            });
        }
        // An end not taken up yet is a run's that was still running, all of them joined now, or a
        // run's that TaskStop stopped, which is never told.
        self.ends.try_iter().for_each(drop);
        stopped
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What the globals of a run ask of the Session for its child workflows, whether its agents run
/// or not, and for its agent() calls where no shared child runner is set: each call is answered at
/// once, so that no callback holds the run (ADR 0088). A child workflow is looked up by name in
/// the catalog the launch read, and a script file is read under the rules of its moment.
struct Offline {
    catalog: Arc<Catalog>,
    runner: Arc<dyn Runner + Send + Sync>,
    reader: Option<paths::Reader>,
}

impl Callbacks for Offline {
    fn agent(&self, _call: AgentCall, answer: Answer) {
        answer.error(NO_AGENTS);
    }

    fn child(&self, reference: &Reference, answer: Resolution) {
        answer.complete(child(
            &self.catalog,
            self.runner.as_ref(),
            self.reader.as_ref(),
            reference,
        ));
    }

    fn progress(&self, _event: Progress) {}

    fn spent(&self) -> u64 {
        0
    }
}

/// The child workflow `reference` names, or whose file it names: its name and the body after
/// its `meta`, once it passed validation and compilation; or why there is none, as the
/// comparator's errors start (chunk-dy1shxyf.js `Zr` and `As`; workflow-names-print.json,
/// c-child, and workflow-paths-print.json, child).
fn child(
    catalog: &Catalog,
    runner: &dyn Runner,
    reader: Option<&paths::Reader>,
    reference: &Reference,
) -> Result<ChildScript, String> {
    let (label, script) = match reference {
        Reference::Name(name) => {
            let Some(found) = catalog.find(name) else {
                return Err(format!(
                    "workflow('{name}'): no workflow with that name. Available: {}",
                    catalog.available()
                ));
            };
            (format!("workflow('{name}')"), found.script.clone())
        }
        Reference::ScriptPath(path) => {
            let label = format!("workflow({{scriptPath: '{path}'}})");
            let script = (reader.ok_or_else(|| NO_FILES.to_owned()))
                .and_then(|reader| reader.now().read(path))
                .map_err(|why| format!("{label}: {why}"))?;
            (label, script)
        }
    };
    let validated = validation::validate(&script, Origin::Stored, runner).map_err(|failure| {
        let text = failure.to_string();
        let text = text.strip_prefix(validation::INVALID).unwrap_or(&text);
        format!("{label}: {text}")
    })?;
    validation::compile(&validated).map_err(|failure| format!("{label}: {failure}"))?;
    Ok(ChildScript {
        name: validated.meta.name.clone(),
        body: validated.body,
    })
}

/// A new run's Task ID: `w` and 8 characters of a-z and 0-9 (workflow-inline-print.json,
/// normalizations).
fn task_id() -> String {
    const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut id = String::from("w");
    for n in 0..8 {
        id.push(DIGITS[(random(n) % DIGITS.len() as u64) as usize] as char);
    }
    id
}

/// A new run ID: `wf_` and the first 12 characters of a version-4 UUID, eight hexadecimal digits,
/// `-` and three more (chunk-8d7sd4x9.js, `wf_${Te().slice(0,12)}`).
fn run_id() -> String {
    let hex = |bits: u64, n: usize| format!("{bits:016x}")[..n].to_owned();
    format!("wf_{}-{}", hex(random(0), 8), hex(random(1), 3))
}

fn random(salt: u64) -> u64 {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    RandomState::new().hash_one((Instant::now(), count, salt))
}

/// What a call that launched, or failed to compile, gives the stream besides its result text:
/// the reference's members in its order (chunk-8d7sd4x9.js, `Ne`; workflow-inline-print.json,
/// toolUseResults). `transcripts` is the run's folder for a launch; `error` a compilation's
/// failure.
fn record(run: &Run, transcripts: Option<&Path>, error: Option<&str>) -> Value {
    let mut record = json!({
        "status": "async_launched",
        "taskId": run.task,
        "taskType": "local_workflow",
        "workflowName": run.name,
        "runId": run.id,
        "summary": run.description,
    });
    if let Some(folder) = transcripts {
        record["transcriptDir"] = json!(folder.display().to_string());
    }
    if let Some(file) = &run.script_file {
        record["scriptPath"] = json!(file.display().to_string());
    }
    if let Some(error) = error {
        record["error"] = json!(error);
    }
    record
}

fn lock(launched: &Launched) -> MutexGuard<'_, Vec<Watch>> {
    launched.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The call that resumes `run` from its saved script, its strings as `quoted` writes them, with
/// `args` when there are any to name; none for a run without a script file or without a journal.
fn resume_call(run: &Run, quoted: fn(&str) -> String, args: Option<&Value>) -> Option<String> {
    run.agents.as_ref().and_then(Agents::journal)?;
    let file = quoted(&run.script_file.as_ref()?.display().to_string());
    let args = args.map_or_else(String::new, |args| format!(", args: {args}"));
    let id = quoted(&run.id);
    Some(format!(
        "Workflow({{scriptPath: {file}, resumeFromRunId: {id}{args}}})"
    ))
}

fn single(text: &str) -> String {
    format!("'{text}'")
}

fn double(text: &str) -> String {
    format!("\"{text}\"")
}

fn json_text(text: &str) -> String {
    Value::from(text).to_string()
}

/// What a launch tells the Model: the Task, its summary, the folder of its agents'
/// transcripts, the file of its script and how to run it again from there, how to resume it when
/// it keeps a journal, and that a notification follows. Ryuzi's own words.
fn launched_text(run: &Run) -> String {
    let mut text = format!(
        "The workflow runs in the background as task {}.\nSummary: {}",
        run.task, run.description
    );
    if let Some(folder) = &run.transcripts {
        text.push_str(&format!(
            "\nTranscripts of its agents go to {}",
            folder.display()
        ));
    }
    if let Some(file) = &run.script_file {
        let file = file.display();
        text.push_str(&format!(
            "\nScript file: {file}\nTo change the workflow, edit that file with Write or Edit, \
             then call Workflow with scriptPath \"{file}\": the script need not be sent \
             again.\nRun ID: {}",
            run.id
        ));
    }
    if let Some(call) = resume_call(run, double, None) {
        text.push_str(&format!(
            "\nTo resume it after you edited the script, or after it was stopped, with the same \
             args if it had any: {call}. Its agent() calls give their saved results up to the \
             first one that failed, changed (edited, added, removed or moved) or never started; \
             that call and every later one run anew. A saved result may be empty: read \
             journal.jsonl before you count on there being something to recover."
        ));
    }
    text.push_str("\n\nA notification arrives when the run has ended.");
    text
}

/// What the result of a launch says after that in the shell, where the panel is: the recorded
/// result names it in print mode too.
pub(super) const PANEL: &str = " Until then /workflows shows its progress.";

/// A new run of `validated`, started by the call `call`, whose output file is `file` and whose
/// agents' transcripts go to `transcripts`, under the ID `resumed` of the run it resumes, or a
/// new one.
fn new_run(
    validated: &Validated,
    call: &str,
    file: PathBuf,
    transcripts: Option<PathBuf>,
    resumed: Option<&str>,
) -> Run {
    let meta = &validated.meta;
    let id = resumed.map_or_else(run_id, str::to_owned);
    let transcripts = transcripts.map(|folder| folder.join(&id));
    Run {
        id,
        task: task_id(),
        title: meta.title.clone().unwrap_or_else(|| meta.name.clone()),
        state: State::Running,
        name: meta.name.clone(),
        description: meta.description.clone(),
        call: call.to_owned(),
        file,
        transcripts,
        args: None,
        script: "".into(),
        script_file: None,
        started: Instant::now(),
        stop: Stop::default(),
        decided: Arc::default(),
        end: Arc::default(),
        settled: Arc::default(),
        thread: None,
        agents: None,
    }
}

/// What the review of `input` shows, its script the one [`launch`] would run: the file's that
/// the decision read, `read`, else a named workflow's own, else the inline one.
pub(super) fn review_of(input: &Input, catalog: &Catalog, read: Option<&str>) -> Review {
    let found = || named(input).and_then(|name| catalog.find(name));
    let script = read
        .map(str::to_owned)
        .or_else(|| found().map(|found| found.script.clone()))
        .or_else(|| input.script.clone())
        .unwrap_or_default();
    Review {
        script,
        args: input.args.clone(),
    }
}

/// What a call launches, once its permission decision let it run: the compilation of its script
/// and, when that passed, the run. Its result text, whether that is an error, and the record of
/// the stream, a text for a script file that turned out not to be one to run; or why no run could
/// be started.
pub(super) struct Launch {
    pub text: String,
    pub error: bool,
    pub record: Value,
}

/// Launches the Workflow `call` of the Session whose output files `output` creates and whose
/// folder `session` is, under the ID of the run it resumes when `reviewed` holds that run's
/// journal: compiles its script, the script `reviewed` read from its `scriptPath`, or that of
/// the workflow its `name` finds, and starts its run in `runs`, whose children the same catalog
/// and reader find and whose agent() calls `agents` runs, or fail without one. A run whose call
/// names no file has its script saved in the Session's folder.
pub(super) fn launch(
    call: &ToolUse,
    runner: Arc<dyn Runner + Send + Sync>,
    runs: &mut Runs,
    session: Option<&Path>,
    agents: Option<Agents>,
    output: impl FnOnce(&str) -> Result<PathBuf, String>,
    reviewed: impl Into<Reviewed>,
) -> Result<Launch, String> {
    let Reviewed {
        catalog,
        reader,
        script: file,
        edited,
        mask,
        resume,
    } = reviewed.into();
    let input = input(call).map_err(|text| text.unwrap_or_default())?;
    if input.resume.is_some() != resume.is_some() {
        return Err("The workflow was not checked before its launch".into());
    }
    let path = script_path(&input);
    // The script to check again before it runs: the edited one, else the file of its path.
    let held = edited.as_ref().or(file.as_ref().filter(|_| path.is_some()));
    let validated = match held {
        Some(file) => {
            // The file's script is held to what an inline one is: its schema, then its `meta`
            // and syntax, both after the decision (workflow-paths-print.json, conflicts).
            if hidden_control(file) {
                return Err(CONTROL.into());
            }
            match validation::validate(file, Origin::Stored, runner.as_ref()) {
                Ok(validated) => validated,
                Err(failure) => {
                    let text = failure.to_string();
                    return Ok(Launch {
                        record: json!(format!("Error: {text}")),
                        text,
                        error: true,
                    });
                }
            }
        }
        None if path.is_some() => {
            return Err("The workflow was not checked before its launch".into())
        }
        None => selected(&input, runner.as_ref(), &catalog)?,
    };
    let transcripts = session.map(|folder| folder.join("subagents").join("workflows"));
    let resumed = input.resume.as_deref();
    let mut run = new_run(&validated, &call.id, PathBuf::new(), transcripts, resumed);
    if let Err(failure) = validation::compile(&validated) {
        let error = failure.to_string();
        return Ok(Launch {
            text: format!("{NOT_LAUNCHED}\n{error}"),
            error: true,
            record: record(&run, None, Some(&error)),
        });
    }
    run.file = output(&run.task)?;
    run.args.clone_from(&input.args);
    // The script that runs: the edited one, else the file's, a named workflow's own, as
    // `selected` picks it, or the inline one.
    let script = match (edited.or(file), named(&input)) {
        (Some(file), _) => file,
        (None, Some(name)) => catalog
            .find(name)
            .map(|found| found.script.clone())
            .unwrap_or_default(),
        (None, None) => input.script.clone().unwrap_or_default(),
    };
    let kept = mask.map_or_else(|| script.clone(), |mask| mask.redact(&script));
    run.script = kept.as_str().into();
    run.script_file = match (path, &reader, session) {
        (Some(path), Some(reader), _) => Some(reader.locate(path)),
        (None, Some(reader), Some(folder)) => {
            let saved = folder
                .join("workflows")
                .join("scripts")
                .join(scripts::file_name(&run.name, &run.id));
            // A script that cannot be saved leaves the launch as it is, which still names the
            // file (chunk-xs8qwraz.js, `gcs`; workflow-paths-print.json, blocked).
            let _ = reader.files.save(&saved, &kept);
            Some(saved)
        }
        _ => None,
    };
    if let Some(agents) = &agents {
        let meta = &validated.meta;
        let phases = meta.phases.iter().flatten().map(|phase| {
            let mut told = json!({"title": phase.title});
            if let Some(detail) = &phase.detail {
                told["detail"] = json!(detail);
            }
            if let Some(model) = &phase.model {
                told["model"] = json!(model);
            }
            told
        });
        let header = records::Header {
            task: run.task.clone(),
            script,
            script_path: (run.script_file.as_ref()).map(|file| file.display().to_string()),
            args: input.args.clone(),
            name: run.name.clone(),
            description: run.description.clone(),
            title: meta.title.clone(),
            phases: phases.collect(),
        };
        if let Some(resume) = resume {
            agents.resume(resume);
        }
        agents.launched(&run.id, header);
    }
    let record = record(&run, run.transcripts.as_deref(), None);
    let offline = Offline {
        catalog: Arc::new(catalog),
        runner: runner.clone(),
        reader,
    };
    let callbacks: Arc<dyn Callbacks> = match &agents {
        Some(agents) => {
            agents.find_children_with(offline);
            agents.set_run(&run.id);
            Arc::new(agents.clone())
        }
        None => Arc::new(offline),
    };
    run.agents = agents;
    let text = launched_text(&run);
    let host = Globals::new(callbacks, runner.clone(), Arc::new(Wall::default()), None);
    runs.launch(runner, host, &validated, input.args, run)?;
    Ok(Launch {
        text,
        error: false,
        record,
    })
}

/// How a run ended, as its notification tells it.
pub(super) struct End {
    pub task: String,
    pub call: String,
    pub file: PathBuf,
    pub description: String,
    pub started: Instant,
    /// The notification's notice, its summary and whether the run completed.
    pub notice: String,
    pub summary: String,
    pub completed: bool,
    /// The usage of every reply the run's agents got ([`Run::usage_by_model`]).
    pub usage: Vec<(Option<String>, Usage)>,
}

impl Runs {
    /// The end of the next run that ended, or none yet.
    pub(super) fn next_end(&mut self) -> Option<End> {
        let (run, outcome, took) = self.ended()?;
        let (status, summary, lines) = told(run, &outcome, took);
        let notice = super::bash::notice(
            NOTICE,
            &run.task,
            &run.call,
            &run.file,
            status,
            &monitor::escape(&summary),
            &lines,
        );
        Some(End {
            task: run.task.clone(),
            call: run.call.clone(),
            file: run.file.clone(),
            description: run.description.clone(),
            started: run.started,
            notice,
            summary,
            completed: status == "completed",
            usage: run.usage_by_model(),
        })
    }
}

/// Has the run's agents write its snapshot: a run that returned completed, one that was stopped
/// was killed, any other failed.
fn snapshot(agents: &Agents, outcome: &Outcome, took: Duration) {
    let (status, result, error) = match outcome {
        Outcome::Returned(value) => ("completed", value.clone(), None),
        Outcome::Stopped => ("killed", Some(Value::Null), Some(ABORTED.to_owned())),
        outcome => ("failed", Some(Value::Null), Some(failure(outcome))),
    };
    agents.ended(status, result, error, took);
}

/// How `run`, which took `took`, ended as its notification tells it: its status, its summary,
/// and the lines after the summary: the result of a run that returned a value and where its
/// journal is, the recovery note of one that failed, why agents and slots of it failed, and the
/// usage with the counts of its agents (chunk-j66yfj5v.js, `Ooa`; workflow-inline-print.json,
/// workflow-agents-print.json and workflow-journal-print.json, notifications).
fn told(run: &Run, outcome: &Outcome, took: Duration) -> (&'static str, String, Vec<String>) {
    let mut lines = Vec::new();
    let status = match outcome {
        Outcome::Returned(_) => "completed",
        _ => "failed",
    };
    let summary = match outcome {
        Outcome::Returned(value) => {
            if let Some(value) = value {
                lines.push(format!("<result>{}</result>", result(&value.to_string())));
            }
            if let Some(journal) = run.agents.as_ref().and_then(Agents::journal) {
                let mut note = diagnostics(&journal);
                if let Some(call) = resume_call(run, single, run.args.as_ref()) {
                    note.push_str(&format!(
                        "\nTo run it again after an edit of the script: {call}. Its agent() calls \
                         give their saved results up to the first one that failed or changed \
                         (edited, added, removed or moved); that call and every later one run \
                         anew. A call a usage limit refused usually runs again without ending \
                         that: finished calls after it still give their saved results."
                    ));
                }
                if let Some(resumed) = run.agents.as_ref().and_then(Agents::resumed) {
                    note.insert_str(0, &format!("{resumed}\n"));
                }
                lines.push(diagnosed(&note));
            }
            format!("Dynamic workflow \"{}\" completed", run.description)
        }
        outcome => {
            if let Some(folder) = &run.transcripts {
                let mut note = format!("Transcripts of the run's agents: {}", folder.display());
                if let Some(call) = resume_call(run, single, run.args.as_ref()) {
                    let resume = format!("To resume after you edit the script: {call}\n");
                    note.insert_str(0, &resume);
                }
                lines.push(format!("<recovery>{}</recovery>", monitor::escape(&note)));
            }
            if let Some(resumed) = run.agents.as_ref().and_then(Agents::resumed) {
                lines.push(diagnosed(&resumed));
            }
            format!(
                "Dynamic workflow \"{}\" failed: {}",
                run.description,
                failure(outcome)
            )
        }
    };
    if let Some(failures) = run.agents.as_ref().and_then(Agents::failures) {
        lines.push(format!(
            "<failures>{}</failures>",
            monitor::escape(&failures)
        ));
    }
    let summary = utf16_prefix(&summary, SUMMARY_UNITS).to_owned();
    let mut counts = run.counts();
    // A completed run counts the agents its end stopped as failed; a failed run counts them
    // neither done nor failed (chunk-j66yfj5v.js `Ooa`: `o==="completed"?G(b,o,...):b`).
    if status == "completed" {
        counts.errors += counts.stopped;
    }
    lines.push(format!(
        "<usage><agent_count>{}</agent_count><agents_done>{}</agents_done><agents_error>{}\
         </agents_error><agents_skipped>{}</agents_skipped><agents_empty_result>{}\
         </agents_empty_result><subagent_tokens>{}</subagent_tokens><tool_uses>{}</tool_uses>\
         <duration_ms>{}</duration_ms></usage>",
        counts.agents,
        counts.done,
        counts.errors,
        counts.skipped,
        counts.empty,
        counts.tokens,
        counts.tool_uses,
        took.as_millis()
    ));
    (status, summary, lines)
}

/// The `<diagnostics>` line of a notification.
fn diagnosed(note: &str) -> String {
    format!("<diagnostics>{}</diagnostics>", monitor::escape(note))
}

/// What a completed run's notification says of its journal: Ryuzi's own words for the
/// comparator's facts (workflow-journal-print.json, ok).
fn diagnostics(journal: &Path) -> String {
    format!(
        "The agents' results: {} holds a {{\"type\":\"result\",...}} line for each agent that \
         completed, with its whole return value.\nIf the result above is empty or not what you \
         expected, read that file before you explain why: an agent may not have returned what \
         the script took it to.",
        journal.display()
    )
}

/// A run's value as JSON, escaped, cut after [`RESULT_UNITS`] UTF-16 code units with a note of
/// how many more there were (Ryuzi's own words for the note).
fn result(json: &str) -> String {
    let escaped = monitor::escape(json);
    let kept = utf16_prefix(&escaped, RESULT_UNITS);
    match utf16_len(&escaped) - utf16_len(kept) {
        0 => escaped,
        cut => format!("{kept}\n… ({cut} more characters of the result are not shown)"),
    }
}

/// What ended a run that did not return: what it threw, with the engine's stack, or Ryuzi's
/// words for a bound or a refusal.
fn failure(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Threw {
            error,
            stack: Some(stack),
        } => format!("{error}\n{}", stack.trim_end()),
        Outcome::Threw { error, .. } => error.clone(),
        Outcome::Refused(Refusal::Syntax(error)) => error.clone(),
        Outcome::Refused(Refusal::TooLarge { units }) => format!(
            "the script is {units} UTF-16 code units long, over the limit of {SCRIPT_BYTES}"
        ),
        Outcome::Exhausted(Bound::Time) => format!(
            "the script ran for {} s without waiting for an answer",
            BOUNDS.stretch.as_secs()
        ),
        Outcome::Exhausted(Bound::Memory) => format!(
            "the script ran out of its {} MiB of memory",
            BOUNDS.memory >> 20
        ),
        Outcome::Stopped | Outcome::Returned(_) => "the run was stopped".into(),
    }
}

#[cfg(test)]
mod tests;
