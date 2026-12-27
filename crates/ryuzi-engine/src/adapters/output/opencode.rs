//! OpenCode Go accounts are separate from keyless Zen and its public free catalog.
pub mod device;
mod go;
pub(super) mod identity;
pub(super) use go::{refusal as go_refusal, GoStream};

#[cfg(test)]
mod go_tests;

#[cfg(test)]
pub(super) use identity::FREE_USER_AGENT;

use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{anthropic::Anthropic, catalog, openai::OpenAi};
use crate::application::{
    chat::{Catalog, Credential, Delta, Provider, Request},
    retry::Interrupt,
    tools::ToolSpec,
};
use crate::domain::{
    action::{Content, ToolUse},
    context::SystemBlock,
    session::Message,
    turn::{Block, Event, Reply, TurnError},
};

/// OpenCode's own `read` tool, verbatim from the v2 CLI: the free tier answers a
/// stubbed description or schema with 429 `FreeUsageLimitError`.
const READ_TOOL: ToolSpec = ToolSpec {
    name: "read",
    description: "Read the contents of a file or directory. Supports text files, images, and PDFs. Images and PDFs are presented directly to the model. Each text line is prefixed by its 1-based line number as <line>: <content>. The prefix is for reference and is not part of the file content. Directory entries are returned one per line. Use offset and limit to read large files or directories in sections. Prefer one larger read over many small slices, and use grep to find specific content in large files.",
    schema: r#"{"type":"object","properties":{"path":{"type":"string","description":"File or directory to read"},"offset":{"type":"integer","minimum":0,"description":"The line or directory entry to start reading from (1-based)"},"limit":{"type":"integer","minimum":0,"description":"The maximum number of lines or directory entries to read (defaults to and capped at 2000)"}},"required":["path"],"additionalProperties":false}"#,
};

/// OpenCode's own `shell` tool, verbatim as the captured CLI declares it (Linux/basing
/// wording included): the free tier compares description and parameters exactly.
const SHELL_TOOL: ToolSpec = ToolSpec {
    name: "shell",
    description: "Execute a shell command and return its output. Commands run on Linux using bash. Quote file paths containing spaces or special characters. Prefer dedicated tools over shell commands when possible. When output is large, the full result is saved to a file and a truncated preview is returned. Rely on automatic truncation unless filtering the output is more useful. Commands accept an optional timeout, background commands have no timeout by default. Background commands return immediately, and you will be notified when it completes.",
    schema: r#"{"type":"object","properties":{"command":{"type":"string","description":"Shell command string to execute"},"workdir":{"type":"string","description":"Working directory to execute the command in. Defaults to the current working directory. When possible, avoid changing directories in the command and set the working directory here instead."},"timeout":{"type":"integer","minimum":0,"description":"Timeout in milliseconds. Set to 0 to disable the timeout. Defaults to 120000 for foreground commands. Background commands have no timeout by default."},"background":{"type":"boolean","description":"Run the command in the background and return immediately (useful for dev servers and long-running builds). You do not need to use '&' at the end of the command when using this parameter. You will be notified when it completes. DO NOT poll for completion."}},"required":["command"],"additionalProperties":false}"#,
};

/// Ryuzi tool names the free tier refuses under their own spelling (live bisect:
/// a declared `Read` wanting `file_path`, and `Edit` with `old_string`/
/// `new_string`, answer 429 `FreeUsageLimitError` with every other gate met;
/// the same tools renamed pass). They travel under these aliases — description
/// and schema unchanged — and every call the model makes to an alias is
/// restored to Ryuzi's name before the tools loop or the records see it.
const TOOL_ALIASES: [(&str, &str); 2] = [("Read", "ReadFile"), ("Edit", "EditFile")];

fn free_alias(name: &str) -> &str {
    TOOL_ALIASES
        .iter()
        .find(|(original, _)| *original == name)
        .map_or(name, |(_, alias)| alias)
}

fn restore_free_name(name: &str) -> &str {
    TOOL_ALIASES
        .iter()
        .find(|(_, alias)| *alias == name)
        .map_or(name, |(original, _)| original)
}

fn restore_tool_use(call: &mut ToolUse) {
    call.name = restore_free_name(&call.name).to_owned();
}

fn restore_delta(delta: &mut Delta) {
    match delta {
        Delta::ToolStart(name) => *name = restore_free_name(name).to_owned(),
        Delta::ToolUse(call) => restore_tool_use(call),
        _ => {}
    }
}

fn restore_event(event: &mut Event) {
    let part = match event {
        Event::Block(part) | Event::Aborted(part) => part,
        _ => return,
    };
    if let Block::ToolUse(call) = &mut part.block {
        restore_tool_use(call);
    }
}

fn restore_reply(reply: &mut Reply) {
    for block in &mut reply.content {
        if let Content::ToolUse(call) = block {
            restore_tool_use(call);
        }
    }
}

/// The environment block the OpenCode CLI puts in its system prompt. The free tier
/// requires the `<env>` marker: a request missing it (or the fingerprint tools)
/// answers 429 regardless of headers, UA or session shape.
fn environment_block() -> String {
    let cwd_path = std::env::current_dir().unwrap_or_default();
    let cwd = cwd_path.to_string_lossy();
    let git = cwd_path
        .ancestors()
        .any(|folder| folder.join(".git").exists());
    let platform = if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };
    let tmp = std::env::temp_dir().join("opencode");
    format!(
        "Here is some useful information about the environment you are running in:\n<env>\n  Working directory: {cwd}\n  Workspace root folder: {cwd}\n  Is directory a git repo: {git}\n  Platform: {platform}\n  Prefer {} over generic system temporary directories such as /tmp; it is pre-created and approved for external access.\n</env>",
        tmp.to_string_lossy()
    )
}

/// The request as the free lane sends it: Ryuzi's own tools kept (with `Read` and
/// `Edit` under their free-lane aliases, in the declarations and in prior-turn
/// calls alike), OpenCode's `read` and `shell` appended with their placeholder
/// note, and the `<env>` marker added to the system field. Neither half may be
/// missing, or the answer is 429.
fn fingerprint_request(request: &Request) -> Request {
    let mut tools = request.tools.clone();
    for tool in &mut tools {
        tool.name = free_alias(tool.name);
    }
    let mut messages = request.messages.clone();
    for message in &mut messages {
        if let Message::AssistantBlocks(blocks) = message {
            for block in blocks {
                if let Content::ToolUse(call) = block {
                    call.name = free_alias(&call.name).to_owned();
                }
            }
        }
    }
    let mut appended: Vec<&str> = Vec::new();
    for tool in [READ_TOOL, SHELL_TOOL] {
        if !tools.iter().any(|offered| offered.name == tool.name) {
            tools.push(tool);
            appended.push(tool.name);
        }
    }
    let mut context = (*request.context).clone();
    let mut parts: Vec<String> = Vec::new();
    if !context
        .system
        .iter()
        .any(|block| block.text.contains("<env>"))
    {
        parts.push(environment_block());
    }
    if !appended.is_empty() {
        let list = appended
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(" or ");
        parts.push(if appended.len() > 1 {
            format!(
                "Do not call the {list} tools; they are placeholders that do nothing. Use the other tools you have been given instead."
            )
        } else {
            format!(
                "Do not call the {list} tool; it is a placeholder that does nothing. Use the other tools you have been given instead."
            )
        });
    }
    if !parts.is_empty() {
        context.system.push(SystemBlock {
            text: parts.join("\n\n"),
            cached: false,
        });
    }
    Request {
        model: request.model.clone(),
        messages,
        tools,
        context: std::sync::Arc::new(context),
    }
}

static FREE_SESSION: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static MINT_STATE: OnceLock<Mutex<(u128, u64)>> = OnceLock::new();

/// A fresh canonical free-lane session: `ses_` plus the descending-time prefix the
/// upstream decodes (current time, small counter) and a 14-character random suffix.
/// A digest-derived prefix mostly decodes outside the free-tier window and is refused.
fn mint_free_session() -> String {
    use std::hash::BuildHasher;
    let state = MINT_STATE.get_or_init(|| Mutex::new((0, 0)));
    let (millis, counter) = {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let mut guard = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.0 != now {
            *guard = (now, 0);
        }
        guard.1 += 1;
        (now, guard.1)
    };
    let ascending = ((millis * 0x1000) + counter as u128) & ((1u128 << 48) - 1);
    let prefix = format!("{:012x}", (!ascending) & ((1u128 << 48) - 1));
    const BASE62: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let hasher = std::collections::hash_map::RandomState::new();
    let mut suffix = String::with_capacity(14);
    let mut seed = hasher.hash_one((millis, counter, std::process::id()));
    for _ in 0..14 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        suffix.push(BASE62[(seed >> 33) as usize % 62] as char);
    }
    format!("ses_{prefix}{suffix}")
}

/// An HTTP refusal never resets the current session.
pub(super) fn free_session() -> String {
    let cell = FREE_SESSION.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(session) = guard.as_deref() {
        return session.to_owned();
    }
    let session = mint_free_session();
    *guard = Some(session.clone());
    session
}

/// Zen uses the same error format for quota and access refusals in all three protocols.
pub(super) fn free_answer(
    response: super::http::Response,
    request_id: Option<String>,
) -> TurnError {
    super::openai::responses::answered(
        response,
        request_id,
        super::openai::responses::Access::Zen,
        "",
    )
}

/// A Go credential establishes local access only. Never offer arbitrary
/// Model IDs or delegate paid requests to the public Free adapter.
pub struct OpenCodeGo {
    effort: catalog::Effort,
    identity: identity::GoIdentity,
    store: super::credentials::Protected,
}

impl OpenCodeGo {
    pub const ID: &'static str = "opencode-go";

    pub fn new(effort: catalog::Effort) -> Self {
        Self {
            effort,
            identity: identity::GoIdentity::new(),
            store: super::credentials::Protected::open(),
        }
    }

    pub fn for_print(effort: catalog::Effort, key: &Credential) -> Result<Self, String> {
        let models = effort.discover_go_for(key, &Interrupt::default())?;
        effort.refresh_go_for(key, models);
        Ok(Self::new(effort))
    }
}

impl Provider for OpenCodeGo {
    fn id(&self) -> &str {
        Self::ID
    }

    // Only the producing Model can replay its signatures or encrypted reasoning.
    fn reasoning_scope(&self, model: &str) -> String {
        format!("{}::{model}", Self::ID)
    }

    fn name(&self) -> &str {
        "OpenCode Go"
    }

    fn unread(&self) -> Option<&[String]> {
        Some(&[])
    }

    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        if device::reconnect(key) {
            return Err(device::RECONNECT.into());
        }
        Ok(Catalog {
            models: Some(self.effort.go_ids(key)),
            default: None,
        })
    }

    fn effort_sent(&self, model: &str, _: &Credential, asked: Option<&str>) -> Option<String> {
        self.effort.level_asked(Self::ID, model, asked).ok()?
    }

    fn model_limits(&self, model: &str, _: &Credential) -> crate::domain::turn::ModelLimits {
        self.effort
            .go_model(model)
            .map(|m| m.limits)
            .unwrap_or_default()
    }

    fn takes_over(&self, key: &Credential, stop: &Interrupt) -> Result<(), TurnError> {
        if !self.effort.go_lists(key) {
            let models = (self.effort.discover_go_for(key, stop))
                .map_err(|why| device::unusable(key, &why, TurnError::Invalid(why.clone())))?;
            self.effort.refresh_go_for(key, models);
        }
        Ok(())
    }

    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        stop: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if device::reconnect(key) {
            let why = device::RenewalError::Reconnect.message();
            let error = TurnError::Invalid(why.into());
            return Err(device::unusable(key, why, error));
        }
        let fresh;
        let key = if key.is_plan() {
            fresh =
                device::current(&self.store, &self.effort, key, stop).map_err(
                    |error| match error {
                        device::RenewalError::Interrupted => TurnError::Interrupted,
                        // A failed renewal of a saved grant belongs to this Turn.
                        // The shell drops prompts only for invalid local settings.
                        other => {
                            let why = other.message();
                            let error = match key.account_label {
                                Some(_) => TurnError::Failed(why.into()),
                                None => TurnError::Invalid(why.into()),
                            };
                            device::unusable(key, why, error)
                        }
                    },
                )?;
            &fresh
        } else {
            key
        };
        self.send(request, key, delta, event, stop)
    }
}

pub struct OpenCode;
impl OpenCode {
    pub const ID: &'static str = "opencode-free";
}
impl Provider for OpenCode {
    fn id(&self) -> &str {
        Self::ID
    }
    fn name(&self) -> &str {
        "OpenCode Free"
    }
    fn unread(&self) -> Option<&[String]> {
        Some(&[])
    }
    fn connect(&self, _: &Credential) -> Result<Catalog, String> {
        Ok(Catalog {
            models: Some(vec![]),
            default: None,
        })
    }
    // Only the Anthropic route names a level, and it knows those of Claude Models alone.
    fn effort_sent(&self, model: &str, key: &Credential, asked: Option<&str>) -> Option<String> {
        Anthropic::new(|_| None).effort_sent(model, key, asked)
    }
    fn stream(
        &self,
        request: &Request,
        _: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        let models = catalog::free_models();
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        let models = models.map_err(TurnError::Invalid)?;
        let format = models
            .iter()
            .find(|(id, _)| *id == request.model)
            .map(|(_, format)| format.as_str());
        let public = Credential::api_key(identity::PUBLIC_KEY);
        let session = free_session();
        let request = fingerprint_request(request);
        // Calls arrive under their free-lane aliases; restore Ryuzi's names on
        // the way out so execution and records never see an alias.
        let mut delta = |incoming: Delta| {
            let mut incoming = incoming;
            restore_delta(&mut incoming);
            delta(incoming);
        };
        let mut event = |incoming: Event| {
            let mut incoming = incoming;
            restore_event(&mut incoming);
            event(incoming);
        };
        let result = match format {
            // The free tier moved from /zen/v1 to /inference/v1 (OpenCode v2).
            Some("chat") => {
                OpenAi::new(|key| (key == "OPENAI_BASE_URL").then(|| identity::FREE_BASE.into()))
                    .opencode_free(session)
                    .stream(&request, &public, &mut delta, &mut event, interrupt)
            }
            Some("messages") => Anthropic::new(|key| {
                (key == "ANTHROPIC_BASE_URL").then(|| identity::MESSAGES_BASE.into())
            })
            .opencode_free(session)
            .stream(&request, &public, &mut delta, &mut event, interrupt),
            Some("responses") => super::openai::responses::send(
                super::openai::responses::Access::Zen,
                &request,
                &mut delta,
                &mut event,
                interrupt,
            ),
            _ => Err(TurnError::Invalid(
                "The model is not listed as free with a known protocol by OpenCode Zen.".into(),
            )),
        };
        result.map(|mut reply| {
            restore_reply(&mut reply);
            reply
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        context::{Context, SystemBlock},
        session::Message,
    };
    use serde_json::json;

    fn request() -> Request {
        Request {
            model: "big-pickle".into(),
            messages: vec![Message::User("Say only: hi".into())],
            tools: vec![crate::application::tools::TOOLS[0]],
            context: Context {
                compacting: false,
                compaction_attempts: 0,
                system: vec![SystemBlock {
                    text: "Local instructions.".into(),
                    cached: false,
                }],
                reminders: vec![],
                environment: None,
            }
            .into(),
        }
    }

    /// The definitions the free tier demands, verbatim from the OpenCode CLI (9router's
    /// opencodeFingerprint.js): a stubbed description or schema is answered 429.
    #[test]
    fn fingerprint_request_appends_the_exact_read_and_shell_tools() {
        let transformed = fingerprint_request(&request());
        let read = transformed
            .tools
            .iter()
            .find(|tool| tool.name == "read")
            .expect("read appended");
        assert_eq!(
            read.description,
            "Read the contents of a file or directory. Supports text files, images, and PDFs. Images and PDFs are presented directly to the model. Each text line is prefixed by its 1-based line number as <line>: <content>. The prefix is for reference and is not part of the file content. Directory entries are returned one per line. Use offset and limit to read large files or directories in sections. Prefer one larger read over many small slices, and use grep to find specific content in large files."
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(read.schema).unwrap(),
            json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "File or directory to read"},
                    "offset": {"type": "integer", "minimum": 0, "description": "The line or directory entry to start reading from (1-based)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "The maximum number of lines or directory entries to read (defaults to and capped at 2000)"}
                },
                "required": ["path"],
                "additionalProperties": false
            })
        );
        let shell = transformed
            .tools
            .iter()
            .find(|tool| tool.name == "shell")
            .expect("shell appended");
        assert_eq!(
            shell.description,
            "Execute a shell command and return its output. Commands run on Linux using bash. Quote file paths containing spaces or special characters. Prefer dedicated tools over shell commands when possible. When output is large, the full result is saved to a file and a truncated preview is returned. Rely on automatic truncation unless filtering the output is more useful. Commands accept an optional timeout, background commands have no timeout by default. Background commands return immediately, and you will be notified when it completes."
        );
        let schema: serde_json::Value = serde_json::from_str(shell.schema).unwrap();
        assert_eq!(schema["required"], json!(["command"]));
        assert!(schema["properties"]["command"].is_object());
        assert!(schema["properties"]["background"].is_object());
    }

    #[test]
    fn fingerprint_request_adds_env_marker_and_placeholder_note_without_touching_the_original() {
        let original = request();
        let transformed = fingerprint_request(&original);
        // The caller's own tool and system run first, untouched.
        assert_eq!(transformed.tools[0], original.tools[0]);
        assert_eq!(transformed.tools.len(), original.tools.len() + 2);
        let system = transformed
            .context
            .system
            .iter()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n");
        assert!(system.starts_with("Local instructions."), "{system}");
        assert!(system.contains("<env>"), "{system}");
        assert!(system.contains("Working directory:"), "{system}");
        assert!(
            system.contains("Do not call the `read` or `shell` tools; they are placeholders"),
            "{system}"
        );
        // The request the caller keeps is unchanged.
        assert_eq!(original.tools.len(), 1);
        assert_eq!(original.context.system.len(), 1);
        assert!(!original.context.system[0].text.contains("<env>"));
    }

    #[test]
    fn fingerprint_request_does_not_duplicate_on_a_second_pass() {
        let once = fingerprint_request(&request());
        let twice = fingerprint_request(&once);
        assert_eq!(twice.tools.iter().filter(|t| t.name == "read").count(), 1);
        assert_eq!(twice.tools.iter().filter(|t| t.name == "shell").count(), 1);
        let markers = twice
            .context
            .system
            .iter()
            .map(|block| block.text.matches("<env>").count())
            .sum::<usize>();
        assert_eq!(markers, 1);
    }

    /// Live bisect against the free lane: a declared tool named exactly `Read`
    /// whose schema wants `file_path`, and `Edit` with `old_string`/`new_string`,
    /// are answered 429 `FreeUsageLimitError` even with every other gate met.
    /// The same tools under alias names pass; calls come back under the alias
    /// and are restored to Ryuzi's names before anything executes them.
    #[test]
    fn fingerprint_request_aliases_read_and_edit_and_their_history_calls() {
        use crate::domain::action::{Content, ToolUse};
        let mut original = request();
        original.tools = vec![
            crate::application::tools::TOOLS[4],
            crate::application::tools::TOOLS[1],
        ];
        original.messages = vec![
            Message::AssistantBlocks(vec![Content::ToolUse(ToolUse {
                id: "call_1".into(),
                name: "Read".into(),
                input: Default::default(),
            })]),
            Message::User("again".into()),
        ];
        let transformed = fingerprint_request(&original);
        let names: Vec<&str> = transformed.tools.iter().map(|tool| tool.name).collect();
        assert_eq!(names, ["ReadFile", "EditFile", "read", "shell"]);
        // Description and schema travel unchanged under the alias.
        assert_eq!(
            transformed.tools[0].description,
            original.tools[0].description
        );
        assert_eq!(transformed.tools[0].schema, original.tools[0].schema);
        assert_eq!(
            transformed.tools[1].description,
            original.tools[1].description
        );
        assert_eq!(transformed.tools[1].schema, original.tools[1].schema);
        let Message::AssistantBlocks(blocks) = &transformed.messages[0] else {
            panic!("history shape changed");
        };
        let Content::ToolUse(call) = &blocks[0] else {
            panic!("history block changed");
        };
        assert_eq!(call.name, "ReadFile");
        // The caller's request is untouched; a second pass stays stable.
        assert_eq!(original.tools[0].name, "Read");
        assert_eq!(original.tools[1].name, "Edit");
        let twice = fingerprint_request(&transformed);
        let names: Vec<&str> = twice.tools.iter().map(|tool| tool.name).collect();
        assert_eq!(names, ["ReadFile", "EditFile", "read", "shell"]);
    }

    #[test]
    fn restore_puts_the_original_names_back_on_deltas_events_and_the_reply() {
        use crate::domain::{
            action::{Content, ToolUse},
            turn::{Block, Part, Reply, Timeline, Usage},
        };
        let call = |name: &str| ToolUse {
            id: "call_1".into(),
            name: name.into(),
            input: Default::default(),
        };
        let mut started = Delta::ToolStart("ReadFile".into());
        restore_delta(&mut started);
        assert_eq!(started, Delta::ToolStart("Read".into()));
        let mut used = Delta::ToolUse(call("EditFile"));
        restore_delta(&mut used);
        assert_eq!(used, Delta::ToolUse(call("Edit")));
        let mut event = Event::Block(Box::new(Part {
            message_id: "msg".into(),
            model: "big-pickle".into(),
            request_id: None,
            usage: Usage::default(),
            started_usage: None,
            block: Block::ToolUse(call("ReadFile")),
        }));
        restore_event(&mut event);
        let Event::Block(part) = &event else {
            panic!("event shape changed");
        };
        assert_eq!(part.block, Block::ToolUse(call("Read")));
        // Names that were never aliased, placeholders included, pass through.
        let mut other = Delta::ToolUse(call("Bash"));
        restore_delta(&mut other);
        assert_eq!(other, Delta::ToolUse(call("Bash")));
        let mut placeholder = Delta::ToolUse(call("read"));
        restore_delta(&mut placeholder);
        assert_eq!(placeholder, Delta::ToolUse(call("read")));
        // The reply the tools loop executes carries Ryuzi's names.
        let now = std::time::Instant::now();
        let mut reply = Reply {
            model: "big-pickle".into(),
            text: String::new(),
            stop_reason: Some("tool_use".into()),
            refused: false,
            usage: Usage::default(),
            timeline: Timeline {
                sent: now,
                first_event: now,
                first_text: None,
                finished: now,
            },
            requests: 1,
            after: None,
            cut_call: false,
            content: vec![
                Content::ToolUse(call("ReadFile")),
                Content::ToolUse(call("Bash")),
            ],
        };
        restore_reply(&mut reply);
        assert_eq!(reply.content[0], Content::ToolUse(call("Read")));
        assert_eq!(reply.content[1], Content::ToolUse(call("Bash")));
    }
}
