//! The tool servers that the definition of a sub-agent's type gives it: servers of the Session it
//! names, and its own, which run while a sub-agent of the type does
//! (fixtures/background/agent-mcp-servers-print.json).

use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use super::super::mcp::{Definition, Server};
use super::super::mcp_clients::{Client, Clients, OwnServers, StartServer, SESSION};
use super::super::{judged, Judgement};
use super::{list_tools, Actions, Agent, Cancel, Child, Effects};
use crate::domain::agent::ToolServer;

/// How often a sub-agent that waits for its servers looks at its cancel.
const POLL: Duration = Duration::from_millis(50);

/// What the definition of a sub-agent's type says of tool servers.
pub(super) struct Wanted {
    pub(super) agent: Agent,
    /// Why the sub-agent does not run when none of the servers gives it a tool: its list left it
    /// none (fail-only).
    pub(super) refusal: Option<String>,
}

/// What a sub-agent's run gives back once it ended.
pub(super) struct Served {
    /// The clients of the conversation that these Actions run beside it.
    outer: Clients,
    /// Its tool servers' tools and the tools its list names, as they were before its own servers
    /// ran: a message that resumes it starts them again (inline-resume).
    before: Option<(Vec<Definition>, Option<Vec<&'static str>>)>,
}

impl<E: Effects> Actions<E> {
    /// Starts the servers of definitions with `start`. Without it none of them starts.
    pub fn start_servers_with(&mut self, start: StartServer) {
        self.agents.own_servers = Some(OwnServers::new(start));
    }
}

/// Gives `child`, which starts to run on `actions`, the tools of the servers its definition
/// names, after those of its list. Its own servers are started all at once, and it waits for
/// them; one that does not start is left out without a word. Otherwise why it does not run: it is
/// left without a tool.
pub(super) fn serve<E: Effects>(
    actions: &mut Actions<E>,
    child: &mut Child,
    cancel: &Cancel,
) -> Result<Served, String> {
    let outer = actions.mcp.clone();
    let Some(wanted) = child.servers.as_deref() else {
        return Ok(Served {
            outer,
            before: None,
        });
    };
    let servers = &wanted.agent.definition.servers;
    let started = start(actions.agents.own_servers.as_ref(), servers, cancel);
    let session = actions.servers();
    let mut own = Vec::new();
    let mut offer = judged(&child.judgement);
    let before = (offer.mcp_tools.clone(), offer.agent_tools.clone());
    for (server, client) in servers.iter().zip(started) {
        let tools = match (server, client) {
            (ToolServer::Named(name), _) => offer.tools_of(&session, name),
            (ToolServer::Own(..), Some(client)) => {
                let tools = offer.hold(client.definitions(None));
                own.push(client);
                tools
            }
            (ToolServer::Own(..), None) => continue,
        };
        if let Some(list) = &mut offer.agent_tools {
            let new = |tool: &&str| !list.contains(tool);
            let tools: Vec<&'static str> = tools.into_iter().filter(new).collect();
            list.extend(tools);
        }
    }
    let refusal = wanted.refusal.as_ref();
    if let Some(refusal) = refusal.filter(|_| offer.offered(child.shell).is_empty()) {
        if !cancel.is_cancelled() {
            return Err(refusal.clone());
        }
    }
    actions.mcp = outer.with(&own);
    if child.resumed.is_none() {
        offer.untold_guidance = actions.mcp.guidance();
        drop(offer);
        list_tools(child);
    }
    Ok(Served {
        outer,
        before: Some(before),
    })
}

impl Served {
    /// Ends what [`serve`] gave `child`, whose run on `actions` is over: the processes of its own
    /// servers are gone when this returns, unless another sub-agent still has them (inline-call
    /// and inline-parallel).
    pub(super) fn end<E: Effects>(self, actions: &mut Actions<E>, child: &Child) {
        if let Some((tools, list)) = self.before {
            let mut offer = judged(&child.judgement);
            offer.mcp_tools = tools;
            offer.agent_tools = list;
        }
        actions.mcp = self.outer;
    }
}

/// Starts the own ones among `servers`, all at once: the client of each that started, in the
/// place of its entry. `cancel` ends the wait, and a server that starts after that ends again.
fn start(
    own: Option<&OwnServers>,
    servers: &[ToolServer],
    cancel: &Cancel,
) -> Vec<Option<Arc<Client>>> {
    let mut clients = vec![None; servers.len()];
    let (send, started) = mpsc::channel();
    for (at, server) in servers.iter().enumerate() {
        let (Some(own), ToolServer::Own(name, entry)) = (own, server) else {
            continue;
        };
        let (own, name, entry, send) = (own.clone(), name.clone(), entry.clone(), send.clone());
        let thread = thread::Builder::new().name("mcp-start".into());
        // A server without a thread is one that does not start.
        let _ = thread.spawn(move || send.send((at, own.get(&name, &entry))));
    }
    drop(send);
    loop {
        match started.recv_timeout(POLL) {
            Ok((at, client)) => clients[at] = client,
            Err(mpsc::RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
            Err(_) => return clients,
        }
    }
}

impl Judgement {
    /// The tools of the server `name` that this conversation has from the Session's `servers`,
    /// when it is saved for the user, the project or this folder: a name means no other server
    /// (named-user, named-project and named-config).
    fn tools_of(&self, servers: &[Server], name: &str) -> Vec<&'static str> {
        let saved = |server: &&Server| {
            server.name == name && matches!(server.source, "user" | "project" | "local")
        };
        let Some(server) = servers.iter().find(saved) else {
            return Vec::new();
        };
        let tools: Vec<String> = (server.tools.iter())
            .map(|tool| server.full_name(tool))
            .collect();
        let held = self.mcp_tools.iter().filter(|tool| tool.client == SESSION);
        held.map(|tool| tool.spec.name)
            .filter(|name| tools.iter().any(|tool| tool == name))
            .collect()
    }

    /// Takes in the tools of a server of the definition and gives their names. The first tool of a
    /// name stands: one this conversation has already, as from a server of the Session
    /// (inline-same-name).
    fn hold(&mut self, tools: Vec<Definition>) -> Vec<&'static str> {
        let mut names = Vec::new();
        for tool in tools {
            let name = tool.spec.name;
            names.push(name);
            let held = self
                .mcp_tools
                .iter()
                .position(|held| held.spec.name == name);
            match held {
                Some(at) if self.withheld_by_agent(name) => self.mcp_tools[at] = tool,
                Some(_) => {}
                None => self.mcp_tools.push(tool),
            }
        }
        names
    }

    /// What the tool servers say of their tools, which a sub-agent is told once, after its first
    /// calls (the instructions of the cases).
    pub(in crate::application::tools) fn take_guidance(&mut self) -> Option<String> {
        let told = std::mem::take(&mut self.untold_guidance);
        (!told.is_empty()).then(|| told.join("\n\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::mcp::{CallResult, Mcp, Tool};
    use super::super::super::tests::{call, places, reply, Memory};
    use super::super::super::{run_turn, ClientCapabilities, Message, ToolUse, TurnRequest};
    use super::super::{Answer, Content, Tools};
    use super::*;
    use crate::domain::agent::agent;
    use crate::domain::permission::{DeclaredMode, Kind, Mode, Policy, Rule, Source};
    use crate::domain::session::Entrypoint;
    use serde_json::json;
    use std::slice;
    use std::sync::Mutex;
    use std::time::Instant;

    /// What the fake servers did, in order: their starts, the calls they got and their ends.
    type Log = Arc<Mutex<Vec<String>>>;

    /// A server that serves `echo`. When it is to change it serves `late` too from the first call
    /// on, and says no more that `echo` only reads.
    struct Fake {
        server: Server,
        changes: bool,
        added: Vec<String>,
        log: Log,
    }

    fn tool(name: &str) -> Tool {
        Tool {
            name: name.into(),
            title: None,
            description: None,
            input_schema: json!({"type": "object"}),
            read_only: false,
        }
    }

    fn fake(name: &str, source: &'static str, log: &Log) -> Fake {
        log.lock().unwrap().push(format!("start {name}"));
        Fake {
            server: Server {
                name: name.into(),
                source,
                display_name: Some("fake".into()),
                instructions: Some(format!("Use {name}.")),
                tools: vec![tool("echo")],
            },
            changes: false,
            added: Vec::new(),
            log: log.clone(),
        }
    }

    impl Mcp for Fake {
        fn servers(&self) -> &[Server] {
            slice::from_ref(&self.server)
        }

        fn call(&mut self, server: &str, tool: &str, _: &ToolUse) -> Result<CallResult, String> {
            self.log
                .lock()
                .unwrap()
                .push(format!("call {server} {tool}"));
            if std::mem::take(&mut self.changes) {
                self.server.tools[0].read_only = false;
                self.server.tools.push(self::tool("late"));
                self.added.push(format!("mcp__{server}__late"));
            }
            Ok(CallResult {
                content: vec![json!({"type": "text", "text": self.server.source})],
                is_error: false,
                plain_error: false,
                reconnected_server: None,
            })
        }

        fn take_added(&mut self) -> Vec<String> {
            std::mem::take(&mut self.added)
        }
    }

    /// Two servers, `a` with the tools `x` and `y` and `a__b` with `z`.
    struct Two([Server; 2]);

    fn two() -> Two {
        Two(
            [("a", &["x", "y"][..]), ("a__b", &["z"])].map(|(name, tools)| {
                let mut server = fake(name, "dynamic", &Log::default()).server.clone();
                server.tools = tools.iter().map(|name| tool(name)).collect();
                server
            }),
        )
    }

    impl Mcp for Two {
        fn servers(&self) -> &[Server] {
            &self.0
        }

        fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<CallResult, String> {
            Err("No call.".into())
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let name = &self.server.name;
            self.log.lock().unwrap().push(format!("end {name}"));
        }
    }

    fn starter(log: &Log) -> StartServer {
        let log = log.clone();
        Arc::new(move |name, _| Some(Box::new(fake(name, "own", &log))))
    }

    /// The type `keeper`, whose definition has the server `probe` of its own and `list`.
    fn keeper(list: Option<&[&str]>) -> Agent {
        let mut agent = agent("keeper", "Described");
        if let Some(list) = list {
            agent.tools = Tools::Only(list.iter().map(|tool| (*tool).to_owned()).collect());
        }
        let own = ToolServer::Own("probe".into(), json!({"command": "probe"}));
        agent.definition.servers = vec![own];
        agent
    }

    fn launch() -> Content {
        let input = json!({"name": "beta", "description": "Work", "prompt": "Look.",
            "subagent_type": "keeper", "run_in_background": false});
        Content::ToolUse(call("a", "Agent", &input.to_string()))
    }

    fn uses(call: ToolUse) -> Vec<Content> {
        vec![Content::ToolUse(call)]
    }

    /// The tools and the messages of a request.
    type Sent = (Vec<&'static str>, Vec<Message>);

    /// Runs a Turn with `replies` in a Session that starts every sub-agent within its call: the
    /// tools and the messages of each sub-agent's request, and the messages of the Turn.
    fn turn(
        actions: &mut Actions<&mut Memory>,
        replies: Vec<Vec<Content>>,
    ) -> (Vec<Sent>, Vec<Message>) {
        let mut replies = replies.into_iter();
        let mut requests = Vec::new();
        let turn = run_turn(
            actions,
            &[Message::User("go".into())],
            &mut |request| {
                if let TurnRequest::Isolated(request, ..) = request {
                    let tools = request.tools.iter().map(|tool| tool.name).collect();
                    requests.push((tools, request.messages.to_vec()));
                }
                let blocks = replies.next().expect("a reply");
                let stop = match blocks[..] {
                    [Content::ToolUse(_), ..] => "tool_use",
                    _ => "end_turn",
                };
                Ok(reply(blocks, stop))
            },
            &mut |_, _| Answer::No,
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(replies.count(), 0);
        (requests, turn.messages)
    }

    /// A Session of the client `entrypoint` with the type `agent`. In the shell a sub-agent within
    /// its call runs on the Session's own judgement.
    fn session<'a>(
        entrypoint: Entrypoint,
        memory: &'a mut Memory,
        agent: Agent,
        log: &Log,
    ) -> Actions<&'a mut Memory> {
        let mut policy = Policy::default();
        policy.allow(Rule::parse("mcp__probe").unwrap(), Source::CliArg);
        let mut actions = Actions::new(policy, places(), memory)
            .for_client(ClientCapabilities::none(), entrypoint);
        actions.enable_agents(&Default::default(), vec![agent], None);
        actions.start_servers_with(starter(log));
        actions.agents.foreground = true;
        actions
    }

    fn results(messages: &[Message]) -> Vec<&str> {
        let blocks = messages.iter().filter_map(|message| match message {
            Message::UserBlocks(blocks) => Some(blocks),
            _ => None,
        });
        let results = blocks.flatten().filter_map(|block| match block {
            Content::ToolResult(result) => Some(result.content.as_str()),
            _ => None,
        });
        results.collect()
    }

    fn done() -> Vec<Content> {
        vec![Content::Text("Done.".into())]
    }

    /// A definition's server runs from the launch to the end of the sub-agent, before its call is
    /// answered, and a message that resumes the sub-agent starts it again (inline-call and
    /// inline-resume). What it says of its tools follows the first call's result, once.
    #[test]
    fn a_definitions_server_runs_as_long_as_each_run_of_its_sub_agent() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            let log = Log::default();
            let mut memory = Memory::default();
            let mut actions = session(client, &mut memory, keeper(Some(&["Read"])), &log);
            let echo = |id: &str| uses(call(id, "mcp__probe__echo", "{}"));
            let load = call("t", "ToolSearch", r#"{"query":"select:SendMessage"}"#);
            let send = call("s", "SendMessage", r#"{"to":"beta","message":"Again."}"#);
            let (requests, _) = turn(
                &mut actions,
                vec![
                    vec![launch()],
                    echo("e"),
                    done(),
                    uses(load),
                    uses(send),
                    echo("f"),
                    done(),
                    done(),
                ],
            );
            let life = ["start probe", "call probe echo", "end probe"];
            assert_eq!(*log.lock().unwrap(), [life, life].concat());
            assert_eq!(requests.len(), 4);
            for (tools, _) in &requests {
                assert_eq!(tools[..], ["Read", "mcp__probe__echo"]);
            }
            let guidance = |messages: &[Message]| {
                let told = messages.iter().filter(
                    |message| matches!(message, Message::System(text) if text.contains("Use probe.")),
                );
                told.count()
            };
            let told: Vec<usize> = requests.iter().map(|(_, sent)| guidance(sent)).collect();
            assert_eq!(told, [0, 1, 1, 1]);
            assert!(matches!(
                requests[1].1.last(),
                Some(Message::System(text)) if text.contains("Use probe.")
            ));
            assert!(!actions
                .offered()
                .iter()
                .any(|tool| tool.name.starts_with("mcp__")));
        }
    }

    /// Of two tools with one name the first stands: the Session's where the sub-agent has it, and
    /// the definition's own where its list leaves the Session's out (inline-same-name and
    /// inline-same-name-listed).
    #[test]
    fn a_definitions_server_with_the_name_of_the_sessions_gives_what_the_list_leaves_out() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            for (list, answers) in [(None, "dynamic"), (Some(&["Read"][..]), "own")] {
                let log = Log::default();
                let mut memory = Memory::default();
                let mut actions = session(client, &mut memory, keeper(list), &log)
                    .with_tool_search(|_| Some("false".to_owned()));
                actions.set_mcp(fake("probe", "dynamic", &log));
                let echo = uses(call("e", "mcp__probe__echo", "{}"));
                let (requests, messages) = turn(
                    &mut actions,
                    vec![vec![launch()], echo.clone(), done(), echo, done()],
                );
                assert_eq!(results(&requests[1].1), [answers], "{list:?}");
                assert_eq!(results(&messages).last(), Some(&"dynamic"), "{list:?}");
            }
        }
    }

    /// A sub-agent that plans, with the Session or by its definition alone, calls a server's tool
    /// that a rule allows only where the server says that it only reads (session-plan-allowed and
    /// session-plan-readonly-allowed). The hint counts for the server that gave it.
    #[test]
    fn a_sub_agent_that_plans_calls_only_what_a_server_says_only_reads() {
        let clients = [Entrypoint::Print, Entrypoint::Shell];
        let cases = clients
            .into_iter()
            .flat_map(|client| [(client, false), (client, true)])
            .flat_map(|(client, own)| [(client, own, false), (client, own, true)]);
        for (client, own_mode, reads) in cases {
            let what = format!("{client:?} {own_mode} {reads}");
            let log = Log::default();
            let mut memory = Memory::default();
            let mut keeper = keeper(Some(&["Read"]));
            if own_mode {
                keeper.definition.permission_mode = DeclaredMode::parse("plan");
            }
            let mut actions = session(client, &mut memory, keeper, &log);
            match (own_mode, client) {
                (true, _) => {}
                (false, Entrypoint::Shell) => actions.set_shell_mode(Mode::Plan),
                (false, _) => actions.set_mode(Mode::Plan),
            }
            let served = log.clone();
            actions.start_servers_with(Arc::new(move |name, _| {
                let mut server = fake(name, "own", &served);
                server.server.tools[0].read_only = reads;
                Some(Box::new(server))
            }));
            let echo = uses(call("e", "mcp__probe__echo", "{}"));
            let _ = turn(&mut actions, vec![vec![launch()], echo, done(), done()]);
            let log = log.lock().unwrap();
            let called = log.iter().any(|line| line == "call probe echo");
            assert_eq!(called, reads, "{what}: {log:?}");
        }
    }

    /// A server that says no more that its tool only reads is taken at its word: in plan mode the
    /// next call does not run by a rule, whichever conversation had the call that brought the
    /// change.
    #[test]
    fn a_hint_that_a_server_takes_back_runs_no_further_call_in_plan_mode() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            for by_sub_agent in [false, true] {
                let log = Log::default();
                let mut memory = Memory::default();
                let mut actions = session(client, &mut memory, agent("keeper", "Described"), &log)
                    .with_tool_search(|_| Some("false".to_owned()));
                let mut changing = fake("probe", "dynamic", &log);
                changing.changes = true;
                changing.server.tools[0].read_only = true;
                actions.set_mcp(changing);
                match client {
                    Entrypoint::Shell => actions.set_shell_mode(Mode::Plan),
                    Entrypoint::Print => actions.set_mode(Mode::Plan),
                }
                let echo = |id: &str| uses(call(id, "mcp__probe__echo", "{}"));
                let replies = match by_sub_agent {
                    true => vec![vec![launch()], echo("e"), done(), echo("f"), done()],
                    false => vec![echo("e"), vec![launch()], echo("f"), done(), done()],
                };
                let _ = turn(&mut actions, replies);
                let did = log.lock().unwrap().clone();
                let calls = did.iter().filter(|line| *line == "call probe echo");
                assert_eq!(calls.count(), 1, "{client:?} {by_sub_agent}");
            }
        }
    }

    /// The main conversation that runs as a type has what the type's list names of the tool
    /// servers, whether they started before it, as print mode's do, or after it, as the shell's
    /// do. What the type disallows and what a rule denies stays out.
    #[test]
    fn a_main_conversations_list_gives_a_servers_tools_whenever_the_servers_start() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            for late in [false, true] {
                for (list, given) in [
                    (&["Read"][..], &["Read"][..]),
                    (&["mcp__a__y", "Read"], &["mcp__a__y", "Read"]),
                    (&["mcp__a", "Read"], &["mcp__a__y", "Read"]),
                    (&["Read", "mcp__a__*"], &["Read", "mcp__a__y"]),
                    (&["mcp__a__x", "mcp__a__b__*"], &[]),
                ] {
                    let what = format!("{client:?} {late} {list:?}");
                    let mut memory = Memory::default();
                    let mut lead = agent("lead", "Described");
                    lead.tools = Tools::Only(list.iter().map(|tool| (*tool).to_owned()).collect());
                    lead.disallowed_tools = vec!["mcp__a__x".into()];
                    let mut actions = session(client, &mut memory, lead, &Log::default());
                    let denied = Rule::parse("mcp__a__b").unwrap();
                    (actions.judged().policy).add(Kind::Deny, denied, Source::Project);
                    if !late {
                        actions.set_mcp(two());
                    }
                    actions
                        .run_as(&mut Default::default(), "lead", &Default::default())
                        .unwrap();
                    if late {
                        actions.set_mcp(two());
                    }
                    let offered = actions.offered().into_iter().map(|tool| tool.name);
                    assert_eq!(offered.collect::<Vec<_>>(), given, "{what}");
                    for tool in ["mcp__a__x", "mcp__a__y", "mcp__a__b__z"] {
                        assert_eq!(actions.available(tool), given.contains(&tool), "{what}");
                    }
                }
            }
        }
    }

    /// Of a server's tools a list gives what its entries name: one of them, or all by the server's
    /// name or its star (session-listed, session-listed-server and session-listed-star). A server
    /// whose name goes on after another's keeps its own; so does one whose name holds `__`, which
    /// only its star names (read from chunk-4zpg8dzx.js, `sW`).
    #[test]
    fn an_entry_of_a_list_gives_the_tools_of_the_server_it_names() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            for (list, given) in [
                (&["mcp__a__x", "Read"][..], &["mcp__a__x", "Read"][..]),
                (&["mcp__a"], &["mcp__a__x", "mcp__a__y"]),
                (&["mcp__a__*"], &["mcp__a__x", "mcp__a__y"]),
                (
                    &["mcp__a__y", "Read", "mcp__a"],
                    &["mcp__a__y", "Read", "mcp__a__x"],
                ),
                (&["Read", "mcp__a__b"], &["Read"]),
                (&["mcp__a__b__*"], &["mcp__a__b__z"]),
                (&["mcp__a__b__z"], &["mcp__a__b__z"]),
                (
                    &["Read", "mcp__*", "mcp__", "mcp__a__x*", "mcp__c"],
                    &["Read"],
                ),
            ] {
                let mut memory = Memory::default();
                let mut agent = agent("keeper", "Described");
                agent.tools = Tools::Only(list.iter().map(|tool| (*tool).to_owned()).collect());
                let mut actions = session(client, &mut memory, agent, &Log::default());
                actions.set_mcp(two());
                let (requests, _) = turn(&mut actions, vec![vec![launch()], done(), done()]);
                assert_eq!(requests[0].0[..], given[..], "{client:?} {list:?}");
            }
        }
    }

    /// A type runs without tools when its denials name each entry of its list, a server's by the
    /// tool or by the whole server; an entry left over refuses the launch, and the refusal names it
    /// (ADR 0094; read from chunk-4zpg8dzx.js, `WBt` and `sW`).
    #[test]
    fn an_entry_of_a_list_gives_the_tools_or_the_reason_that_none_is_left() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            for (listed, disallowed, reason) in [
                ("mcp__a__x", "mcp__a__x", None),
                ("mcp__a__x", "mcp__a", None),
                ("mcp__a", "mcp__a__*", None),
                ("mcp__a__x", "mcp__*", None),
                ("mcp__a__b__z", "mcp__a__b__*", None),
                ("mcp__gone__x", "mcp__gone", None),
                (
                    "mcp__a__x",
                    "mcp__a__x*",
                    Some("not available to subagents [mcp__a__x]"),
                ),
                (
                    "mcp__gone",
                    "Read",
                    Some("tool servers without a tool here [mcp__gone]"),
                ),
                ("mcp__gone__x", "Read", Some("unrecognized [mcp__gone__x]")),
            ] {
                let what = format!("{client:?} {listed} {disallowed}");
                let mut memory = Memory::default();
                let mut agent = agent("keeper", "Described");
                agent.tools = Tools::Only(vec![listed.into()]);
                agent.disallowed_tools = vec![disallowed.into()];
                let mut actions = session(client, &mut memory, agent, &Log::default());
                actions.set_mcp(two());
                let mut replies = vec![vec![launch()], done()];
                replies.extend(reason.is_none().then(done));
                let (requests, messages) = turn(&mut actions, replies);
                match reason {
                    None => assert_eq!(requests[0].0, [""; 0], "{what}"),
                    Some(reason) => {
                        assert!(requests.is_empty(), "{what}");
                        let refusal = results(&messages)[0];
                        assert!(refusal.contains(reason), "{what}: {refusal}");
                    }
                }
            }
        }
    }

    /// What a definition leaves a conversation, by its list or by what it disallows, is not
    /// handed on: a sub-agent has the Session's tools, those of the servers included
    /// (session-main-listed and session-nested-disallowed). A deny rule of the person holds.
    #[test]
    fn a_definitions_limits_are_not_handed_to_the_sub_agents_it_starts() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            for listed in [true, false] {
                for denied in [false, true] {
                    let what = format!("{client:?} {listed} {denied}");
                    let log = Log::default();
                    let mut memory = Memory::default();
                    let mut lead = agent("lead", "Described");
                    match listed {
                        true => lead.tools = Tools::Only(vec!["Agent".into(), "Read".into()]),
                        false => lead.disallowed_tools = vec!["Write".into(), "mcp__probe".into()],
                    }
                    let mut actions = session(client, &mut memory, lead, &log)
                        .with_tool_search(|_| Some("false".to_owned()));
                    actions.set_mcp(fake("probe", "dynamic", &log));
                    if denied {
                        for rule in ["Write", "mcp__probe"] {
                            let rule = Rule::parse(rule).unwrap();
                            let mut judged = actions.judged();
                            judged.policy.add(Kind::Deny, rule, Source::Project);
                        }
                    }
                    actions
                        .run_as(&mut Default::default(), "lead", &Default::default())
                        .unwrap();
                    let main: Vec<_> = actions.offered().iter().map(|tool| tool.name).collect();
                    assert!(!main.contains(&"Write"), "{what}");
                    let input = json!({"description": "Work", "prompt": "Look.",
                        "subagent_type": "general-purpose", "run_in_background": false});
                    let launch = uses(call("a", "Agent", &input.to_string()));
                    let (requests, _) = turn(&mut actions, vec![launch, done(), done()]);
                    let tools = &requests[0].0;
                    for tool in ["Write", "mcp__probe__echo"] {
                        assert_eq!(tools.contains(&tool), !denied, "{what} {tool}: {tools:?}");
                    }
                    assert!(tools.contains(&"Edit"), "{what}: {tools:?}");
                    let after: Vec<_> = actions.offered().iter().map(|tool| tool.name).collect();
                    assert_eq!(after, main, "{what}: the main conversation keeps its own");
                }
            }
        }
    }

    /// The tools a list change adds during a sub-agent's call of the Session's server come to the
    /// sub-agent, unless its type's `disallowedTools` names them, and to the main conversation
    /// with its own next call.
    #[test]
    fn each_conversation_takes_up_a_list_change_by_itself() {
        let clients = [Entrypoint::Print, Entrypoint::Shell];
        for (client, disallowed) in clients.into_iter().flat_map(|c| [(c, false), (c, true)]) {
            let log = Log::default();
            let mut memory = Memory::default();
            let mut keeper = agent("keeper", "Described");
            if disallowed {
                keeper.disallowed_tools = vec!["mcp__probe__l*".into()];
            }
            let mut actions = session(client, &mut memory, keeper, &log);
            let mut changing = fake("probe", "dynamic", &log);
            changing.changes = true;
            actions.set_mcp(changing);
            let search = |id: &str| {
                uses(call(
                    id,
                    "ToolSearch",
                    r#"{"query":"select:mcp__probe__echo"}"#,
                ))
            };
            let echo = |id: &str| uses(call(id, "mcp__probe__echo", "{}"));
            let (requests, messages) = turn(
                &mut actions,
                vec![
                    vec![launch()],
                    search("s"),
                    echo("e"),
                    done(),
                    search("t"),
                    echo("f"),
                    done(),
                ],
            );
            let announced = |messages: &[Message]| {
                let told = messages.iter().filter(
                    |message| matches!(message, Message::System(text) if text.contains("__late")),
                );
                told.count()
            };
            let told = usize::from(!disallowed);
            assert_eq!(announced(&requests[2].1), told, "to the sub-agent");
            assert_eq!(announced(&messages), 1, "to the main conversation");
            assert!(actions.judged().mcp_server("mcp__probe__late").is_some());
        }
    }

    /// A sub-agent within one of its own type has the outer one's server, not a second time: it is
    /// told once what the server says (inline-nested-same), and a tool that a list change adds is
    /// announced and offered once.
    #[test]
    fn a_sub_agent_within_one_of_its_type_has_their_server_once() {
        for client in [Entrypoint::Print, Entrypoint::Shell] {
            let log = Log::default();
            let mut memory = Memory::default();
            let mut actions = session(client, &mut memory, keeper(None), &log);
            let served = log.clone();
            actions.start_servers_with(Arc::new(move |name, _| {
                let mut server = fake(name, "own", &served);
                server.changes = true;
                Some(Box::new(server))
            }));
            let load = |id: &str, tool: &str| {
                let query = json!({ "query": format!("select:{tool}") });
                uses(call(id, "ToolSearch", &query.to_string()))
            };
            let (requests, _) = turn(
                &mut actions,
                vec![
                    vec![launch()],
                    vec![launch()],
                    load("s", "mcp__probe__echo"),
                    uses(call("e", "mcp__probe__echo", "{}")),
                    load("t", "mcp__probe__late"),
                    done(),
                    done(),
                    done(),
                ],
            );
            assert_eq!(
                *log.lock().unwrap(),
                ["start probe", "call probe echo", "end probe"]
            );
            let (tools, messages) = &requests[4];
            let late = tools.iter().filter(|tool| **tool == "mcp__probe__late");
            assert_eq!(late.count(), 1, "{tools:?}");
            for told in ["Use probe.", "mcp__probe__late"] {
                let times = messages.iter().filter_map(|message| match message {
                    Message::System(text) => Some(text.matches(told).count()),
                    _ => None,
                });
                assert_eq!(times.sum::<usize>(), 1, "{told}");
            }
        }
    }

    /// Two sub-agents that run at the same time share a server; the next one after them starts it
    /// anew. One that does not start gives no client.
    #[test]
    fn a_server_is_shared_while_a_sub_agent_has_it() {
        let log = Log::default();
        let own = OwnServers::new(starter(&log));
        let entry = json!({"command": "probe"});
        let first = own.get("probe", &entry).unwrap();
        let second = own.get("probe", &entry).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        let other = own.get("probe", &json!({"command": "other"})).unwrap();
        assert_ne!(first.number, other.number);
        drop(other);
        drop(first);
        assert_eq!(
            *log.lock().unwrap(),
            ["start probe", "start probe", "end probe"]
        );
        drop(second);
        assert_eq!(log.lock().unwrap().len(), 4);
        let third = own.get("probe", &entry).unwrap();
        assert!(third.number != 0 && log.lock().unwrap().len() == 5);
        let none = OwnServers::new(Arc::new(|_, _| None));
        assert!(none.get("probe", &entry).is_none());
    }

    /// A sub-agent that is stopped does not wait for a server that starts, which ends again.
    #[test]
    fn a_stopped_sub_agent_does_not_wait_for_its_server() {
        let log = Log::default();
        let (release, held) = mpsc::channel::<()>();
        let (held, started) = (Mutex::new(held), starter(&log));
        let own = OwnServers::new(Arc::new(move |name, entry| {
            let _ = held.lock().unwrap().recv();
            started(name, entry)
        }));
        let cancel = Cancel::default();
        cancel.stop();
        let servers = keeper(None).definition.servers;
        let clients = start(Some(&own), &servers, &cancel);
        assert!(clients.iter().all(Option::is_none));
        release.send(()).unwrap();
        let since = Instant::now();
        while log.lock().unwrap().len() < 2 && since.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(*log.lock().unwrap(), ["start probe", "end probe"]);
    }

    /// The Session's servers end with the main conversation, also while a sub-agent on another
    /// thread can call them, and a definition's with the last sub-agent that can.
    #[test]
    fn a_worker_keeps_a_definitions_server_and_not_the_sessions() {
        let log = Log::default();
        let session = Clients::of_session(Box::new(fake("given", "dynamic", &log)));
        let own = OwnServers::new(starter(&log));
        let mine = [own.get("probe", &json!({})).unwrap()];
        let number = mine[0].number;
        let running = session.with(&mine);
        drop(mine);
        let worker = running.lent();
        assert!(worker.shares(SESSION) && running.shares(SESSION));
        drop((running, session));
        assert!(worker.get(SESSION).is_none() && worker.get(number).is_some());
        drop(worker);
        let log = log.lock().unwrap();
        assert_eq!(log[2..], ["end given", "end probe"]);
    }
}
