//! ListAgents, SendMessage and /list-agents: the sub-agents of the main conversation a message
//! can reach, the Session's own name, and the checks and the lookup of a message's recipient
//! (F12 R18, R19; fixtures/background/list-agents-and-send-message-120x40.json,
//! list-agents-command-120x40.json and list-agents-command-print.json; the comparator's
//! chunk-k56wtb0k.js, chunk-wyfs82a7.js `Mna` and `gxc`, and chunk-nkgzbsyw.js). A message to a
//! teammate, or from one, reaches its inbox ([`super::team`]). Other Sessions (ticket 10) and the
//! delivery to a sub-agent (56) or its resumption (57) are not built: a sub-agent the lookup
//! finds is not sent to.
use super::team::{self, Sender};
use super::{Actions, Effects, Entrypoint, Grant, Report, ToolResult, ToolSpec, ToolUse};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// ListAgents, offered directly to the main conversation alone (list-agents-command-120x40.json,
/// expected.definitions and expected.requests).
pub const LIST: ToolSpec = ToolSpec {
    name: "ListAgents",
    description: "Lists the agents a message from you can reach with SendMessage: the \
                  sub-agents of this session, each with its name and ref or its agent ID, its \
                  type, its state and how long ago it started. The listing begins with this \
                  session's own name and ref, which other sessions use for it.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"channel":{"description":"Not used in this build: leave it out.","type":"string","maxLength":256},"q":{"description":"Not used in this build: leave it out.","type":"string","maxLength":256},"cursor":{"description":"The cursor a long listing ended with, to list its next page. Leave it out to list from the start.","type":"string","maxLength":256}},"additionalProperties":false}"#,
};

/// SendMessage, a deferred tool (list-agents-and-send-message-120x40.json,
/// expected.definitions.SendMessage, with the constraints in list-agents-command-120x40.json).
pub const SEND: ToolSpec = ToolSpec {
    name: "SendMessage",
    description: "Sends a message to another agent. When you mean to tell, ask or answer \
                  another agent, use this tool: your plain text reaches no other agent. Name \
                  the recipient in to: an agent ID from a background agent's launch result, or \
                  a name ListAgents shows. Call ListAgents to see who you can message. Do not \
                  wait or poll for an answer: a reply, if one comes, arrives later as a message \
                  of its own.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"to":{"description":"The recipient: an agent ID, or a name as ListAgents shows it","type":"string","allOf":[{"pattern":"^[^\\n\\r]*$"},{"pattern":"^[\\s\\S]{0,300}$"}]},"summary":{"description":"A short preview of the message, in a few words","type":"string","maxLength":200},"message":{"description":"What to send","default":"","type":"string"},"notify_when_idle":{"description":"Ask to be told when the recipient, a session on this machine, next goes idle. Sub-agents do not take it","type":"boolean"}},"required":["to","message"],"additionalProperties":false}"#,
};

/// Whether `name` is ListAgents or SendMessage.
pub fn is_tool(name: &str) -> bool {
    name == LIST.name || name == SEND.name
}

/// A sub-agent's state as a listing names it (the comparator's task statuses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    /// A teammate that waits for mail.
    Idle,
    Completed,
    Failed,
    /// Stopped before its end: by TaskStop, the background panel or a budget.
    Killed,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Running => "running",
            Status::Idle => "idle",
            Status::Completed => "completed",
            Status::Failed => "failed",
            Status::Killed => "killed",
        }
    }
}

/// A background sub-agent of the main conversation, kept from its launch on, after its end too,
/// for listing and lookup, or a teammate of its roster: its agent ID, the name its call gave, its
/// type, when its call started it and its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: Option<String>,
    pub kind: String,
    pub started: Instant,
    pub status: Status,
    /// Whether it is a teammate, listed apart from the sub-agents.
    pub teammate: bool,
    ended: Option<Instant>,
}

impl Listed {
    /// The sub-agent `id` of type `kind` that the Agent `call` launched at `started`, running.
    pub(super) fn launched(call: &ToolUse, id: &str, kind: &str, started: Instant) -> Listed {
        Listed {
            id: id.to_owned(),
            name: call
                .text("name")
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            kind: kind.to_owned(),
            started,
            status: Status::Running,
            teammate: false,
            ended: None,
        }
    }

    /// A teammate on the roster.
    fn teammate(member: team::Teammate) -> Listed {
        Listed {
            id: member.id,
            name: Some(member.name),
            kind: member.kind,
            started: member.started,
            status: match member.idle {
                true => Status::Idle,
                false => Status::Running,
            },
            teammate: true,
            ended: None,
        }
    }

    pub(super) fn finish(&mut self, status: Status) {
        self.status = status;
        self.ended = Some(Instant::now());
    }

    /// Ordinary ended tasks expire after 30 seconds (chunk-apeq4vjx.js EYr,
    /// chunk-s8tbmrxs.js yW and B). Check on launch as well as on lookup so
    /// a Session that never asks for a listing also releases old recipients.
    pub(super) fn retained(&self, now: Instant) -> bool {
        self.ended
            .is_none_or(|end| now.saturating_duration_since(end) < Duration::from_secs(30))
    }
}

/// The name other sessions use for this one and its ref: the workspace folder's name with two
/// hexadecimal characters, and six in brackets (list-agents-command-120x40.json, `{suffix}` and
/// `{short}`). The comparator takes them from its registration on the machine, which Ryuzi does
/// not have yet (ticket 71). Use the Session ID when available, or a process seed for a
/// standalone command with no journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub name: String,
    pub reference: String,
}

/// The Identity of this process in the workspace `root`.
pub fn identity(root: &Path) -> Identity {
    static SEED: OnceLock<String> = OnceLock::new();
    let seed = SEED.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        format!("{}:{nanos}", std::process::id())
    });
    session_identity(root, seed)
}

fn session_identity(root: &Path, seed: &str) -> Identity {
    let folder = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "session".to_owned());
    Identity {
        name: format!("{folder}-{}", &digest(&format!("name:{seed}"))[..2]),
        reference: digest(&format!("session:{seed}"))[..6].to_owned(),
    }
}

/// The first hexadecimal digits of the SHA-256 of `text`, lowercase.
fn digest(text: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    digest.as_ref()[..6]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A named sub-agent's ref: the comparator's, from its agent ID (list-agents-command-120x40.json,
/// listResult.refForm; chunk-z91079e9.js `pin`).
fn reference(id: &str) -> String {
    digest(&format!("subagent:{id}"))[..6].to_owned()
}

/// An age as a listing gives it: its most significant unit, seconds rounded down below a
/// minute and to the nearest second above it (chunk-k1v8mcjf.js `Mn`, mostSignificantOnly).
fn age(elapsed: Duration) -> String {
    let ms = elapsed.as_millis();
    if ms < 60_000 {
        return format!("{}s", ms / 1000);
    }
    let (mut days, mut hours) = (ms / 86_400_000, ms % 86_400_000 / 3_600_000);
    let mut minutes = ms % 3_600_000 / 60_000;
    let seconds = (ms % 60_000 + 500) / 1000;
    if seconds == 60 {
        minutes += 1;
    }
    if minutes == 60 {
        minutes = 0;
        hours += 1;
    }
    if hours == 24 {
        hours = 0;
        days += 1;
    }
    match (days, hours, minutes) {
        (0, 0, 0) => format!("{}s", seconds % 60),
        (0, 0, minutes) => format!("{minutes}m"),
        (0, hours, _) => format!("{hours}h"),
        (days, ..) => format!("{days}d"),
    }
}

/// What /list-agents prints: this Session's name, then its sub-agents with their states, or that
/// none can be reached (list-agents-command-120x40.json, list-empty, list-running and
/// list-completed; list-agents-command-print.json; chunk-wyfs82a7.js `Mna`). The person reads
/// it, so it follows the recording with Ryuzi named in place of the comparator (ADR 0003).
pub fn command_text(identity: &Identity, agents: &[Listed], now: Instant) -> String {
    let own = format!(
        "This session: {} [{}] (the name other sessions use to message it)",
        identity.name, identity.reference
    );
    if agents.is_empty() {
        return format!(
            "{own}\n\nNo subagents, teammates or other Ryuzi sessions — no other session is \
             running on this machine right now; peer messaging itself is available."
        );
    }
    let row = |agent: &Listed| {
        let shown = match &agent.name {
            Some(name) => format!("{name}  ·  {}", agent.kind),
            None => agent.kind.clone(),
        };
        format!(
            "  [{}]  ·  {shown}  ·  started {} ago",
            agent.status.word(),
            age(now.saturating_duration_since(agent.started))
        )
    };
    format!("{own}\n\n{}", sections(agents, row))
}

/// The sub-agents and then the teammates, each under their heading with a row for each
/// (team-in-process-120x40.json, t-life `list`; chunk-wyfs82a7.js `Mna`).
fn sections(agents: &[Listed], row: impl Fn(&Listed) -> String) -> String {
    let section = |heading: &str, teammate: bool| {
        let rows: Vec<String> = agents
            .iter()
            .filter(|agent| agent.teammate == teammate)
            .map(&row)
            .collect();
        (!rows.is_empty()).then(|| format!("{heading} ({}):\n{}", rows.len(), rows.join("\n")))
    };
    [section("Subagents", false), section("Teammates", true)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// What ListAgents gives the Model: this Session's name and ref in Ryuzi's words (ADR 0025 as
/// amended by ADR 0079), then the sub-agents in the comparator's rows, or Ryuzi's words that no
/// agent is reachable (list-agents-and-send-message-120x40.json, expected.listResults; facts:
/// the name and ref other sessions use, the ref in brackets, the Session is not listed and a
/// message to it reaches the caller; no other Ryuzi session runs on this machine, so no agent is
/// reachable).
fn tool_text(identity: &Identity, agents: &[Listed], now: Instant) -> String {
    let own = format!(
        "This session is {} [{}]: other sessions message it under that name, with its short \
         ref in the brackets. It is not in this listing, since a message to it would reach you.",
        identity.name, identity.reference
    );
    if agents.is_empty() {
        return format!(
            "{own}\n\nNo agent is reachable: no other Ryuzi session is running on this machine \
             right now. A session shows up here once it starts."
        );
    }
    let row = |agent: &Listed| {
        let shown = match &agent.name {
            Some(name) => format!("{name} [{}]", reference(&agent.id)),
            None => agent.id.clone(),
        };
        format!(
            "  {shown}  ·  {}  ·  {}  ·  started {} ago",
            agent.kind,
            agent.status.word(),
            age(now.saturating_duration_since(agent.started))
        )
    };
    format!("{own}\n\n{}", sections(agents, row))
}

/// The refusal of a SendMessage input before any lookup, in the comparator's words, which a
/// program parses (chunk-nkgzbsyw.js `validateInput`): a broadcast (list-agents-command-120x40.json,
/// sends) and an address with an at sign (list-agents-and-send-message-120x40.json, run 3).
pub(super) fn refusal(call: &ToolUse) -> Option<String> {
    let to = call.text("to")?;
    if to == "*" {
        return Some(
            r#"broadcast (to: "*") is no longer supported — send a message per recipient"#.into(),
        );
    }
    to.contains('@')
        .then(|| "to must be a bare teammate name — there is only one team per session".to_owned())
}

/// The sub-agent `to` names among `agents`: by its agent ID, or by the name its call gave.
pub fn lookup<'a>(agents: &'a [Listed], to: &str) -> Option<&'a Listed> {
    agents
        .iter()
        .rev()
        .find(|agent| agent.id == to || agent.name.as_deref() == Some(to))
}

/// The first sentence of the answer to a send whose recipient is not reachable, which a program
/// parses (list-agents-and-send-message-120x40.json, run 2).
fn unreachable(to: &str) -> String {
    format!("No agent named '{to}' is reachable.")
}

/// SendMessage's answer to `call`, for a caller that `lists`, whose tools hold ListAgents: a
/// JSON object with `success` and `message`. A recipient the lookup does not find is not
/// reachable, with Ryuzi's guidance after the first sentence (ADR 0025; facts: ListAgents lists
/// everyone the caller can message, or, for a caller without it, check the spelling or use the
/// agent ID of a background agent's launch result). A sub-agent it finds is not sent to: that
/// delivery is ticket 56's and 57's.
fn answer(agents: &[Listed], call: &ToolUse, lists: bool) -> String {
    let to = call.text("to").unwrap_or_default();
    let message = match lookup(agents, to) {
        None if lists => format!(
            "{}\nCall ListAgents for everyone you can message.",
            unreachable(to)
        ),
        None => format!(
            "{}\nCheck the spelling, or use the agent ID a background agent's launch result \
             gave.",
            unreachable(to)
        ),
        Some(agent) => format!(
            "Not sent: {} is a sub-agent of this session, and Ryuzi cannot deliver a message \
             to a sub-agent yet.",
            agent.name.as_deref().unwrap_or(&agent.id)
        ),
    };
    json!({"success": false, "message": message}).to_string()
}

/// The row the shell shows under a SendMessage call for its result `content`, or None for none
/// (list-agents-command-120x40.json, sends: `Not sent — no agent named 'nobody' is reachable.`).
/// A refusal shows as any tool's error.
pub fn shown(content: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(content).ok()?;
    let message = answer["message"].as_str()?;
    if answer["success"] != false {
        return None;
    }
    let first = message.lines().next().unwrap_or_default();
    match first.strip_prefix("No agent named ") {
        Some(rest) if first.ends_with(" is reachable.") => {
            Some(format!("Not sent — no agent named {rest}"))
        }
        _ => Some(format!(
            "Not sent — {}",
            first.strip_prefix("Not sent: ").unwrap_or(first)
        )),
    }
}

impl<E: Effects> Actions<E> {
    fn listed_agents_at(&mut self, now: Instant) -> Vec<Listed> {
        self.agents.listed.retain(|agent| agent.retained(now));
        let mut agents = self.agents.listed.clone();
        let members = self.agents.team.members();
        agents.extend(members.into_iter().map(Listed::teammate));
        agents
    }

    /// Delivers the SendMessage `call` to the teammate or, from a teammate or its sub-agent, the
    /// lead it names: the answer, or None when it names nobody on the team. The first sentence is
    /// the comparator's, which a program parses; the rest is Ryuzi's own
    /// (team-in-process-120x40.json, t-life and t-message).
    fn deliver(&mut self, call: &ToolUse) -> Option<String> {
        let teammate = self.judged().teammate.clone();
        let from = match (&self.agent_owner, &teammate) {
            (None, _) => Sender::Lead,
            (Some(own), Some(name)) if self.agents.team.is(&own.id, name) => Sender::Teammate(name),
            (Some(own), of) => Sender::SubAgent(&own.id, of.as_deref()),
        };
        let to = call.text("to")?;
        let (summary, text) = (
            call.text("summary"),
            call.text("message").unwrap_or_default(),
        );
        let (to, routing) = self.agents.team.send(from, to, summary, text)?;
        let message = format!(
            "Message sent to {to}'s inbox. A busy {to} reads it only once its current turn has \
             ended."
        );
        let answer = json!({"success": true, "message": message, "msg_id": team::message_id(),
            "routing": routing});
        Some(answer.to_string())
    }

    /// The sub-agents of this conversation from their launches on, with the ends that arrived
    /// taken up first, so that each state is current.
    pub fn listed_agents(&mut self) -> Vec<Listed> {
        // Only drain the agent channel. Polling unrelated commands here could join a
        // command thread under the Actions lock. Preserve print mode's end records.
        let pending = self.taken.len();
        self.take_arrivals();
        if self.taken.len() > pending && self.judged().entrypoint == Entrypoint::Print {
            self.untold.extend(self.taken.range(pending..).cloned());
        }
        self.listed_agents_at(Instant::now())
    }

    /// The Identity of this Session.
    fn identity(&self) -> Identity {
        let places = self.places();
        let root = places.root().map(Path::to_path_buf);
        let root = root.unwrap_or_else(|| self.cwd());
        match &self.session {
            Some((id, _)) => session_identity(&root, id),
            None => identity(&root),
        }
    }

    /// What /list-agents prints now.
    pub fn list_agents_text(&mut self) -> String {
        let agents = self.listed_agents();
        command_text(&self.identity(), &agents, Instant::now())
    }

    /// Runs a ListAgents or SendMessage `call`, allowed under `grant`.
    pub(super) fn run_messaging(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let agents = self.listed_agents();
        let text = match call.name == LIST.name {
            true => tool_text(&self.identity(), &agents, Instant::now()),
            false => (self.deliver(call))
                .unwrap_or_else(|| answer(&agents, call, self.available(LIST.name))),
        };
        let report = Report::Ran {
            grant,
            shell: None,
            change: None,
        };
        let result = ToolResult {
            text_block: call.name == SEND.name,
            ..ToolResult::ran(&call.id, text, None)
        };
        (result, report)
    }
}

#[cfg(test)]
mod tests;
