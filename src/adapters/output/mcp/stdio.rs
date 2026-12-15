//! Starting a configured peer and keeping its process tree for the lifetime of its pipes.

use std::env;
use std::io::{self, BufReader};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::{Error, StdioConfig};
use crate::adapters::output::{profile, tools};
use crate::domain::plugin::Plugin;
#[cfg(windows)]
use tools::job;

impl StdioConfig {
    fn launch_config(&self, plugin: Option<&Plugin>) -> Result<Self, Error> {
        let Some(plugin) = plugin else {
            return self.expanded(|name| env::var(name).ok());
        };
        // A hook can create this directory. The server receives the path only.
        let data = profile::data_dir()
            .ok_or_else(|| Error::Failed("No plugin data directory".into()))?
            .join("plugins/data")
            .join(format!("{}-inline", plugin.name));
        let root = profile::project_key(&plugin.root);
        let data = profile::project_key(&data);
        let mut config = self.expanded(|name| match name {
            "RYUZI_PLUGIN_ROOT" => Some(root.clone()),
            "RYUZI_PLUGIN_DATA" => Some(data.clone()),
            _ => env::var(name).ok(),
        })?;
        config.env.insert("RYUZI_PLUGIN_ROOT".into(), root);
        config.env.insert("RYUZI_PLUGIN_DATA".into(), data);
        Ok(config)
    }

    fn expanded(&self, var: impl Fn(&str) -> Option<String>) -> Result<Self, Error> {
        let expand = |value: &String| {
            let mut rest = value.as_str();
            let mut expanded = String::new();
            while let Some((prefix, after)) = rest.split_once("${") {
                let Some((expression, tail)) = after.split_once('}') else {
                    break;
                };
                expanded.push_str(prefix);
                let (name, fallback) = match expression.split_once(":-") {
                    Some((name, default)) => (name, Some(default)),
                    None => (expression, None),
                };
                let value = var(name)
                    .or_else(|| fallback.map(str::to_owned))
                    .ok_or_else(|| Error::Failed(format!("Unset environment variable: {name}")))?;
                expanded.push_str(&value);
                rest = tail;
            }
            expanded.push_str(rest);
            Ok::<_, Error>(expanded)
        };
        Ok(Self {
            command: expand(&self.command)?,
            args: self.args.iter().map(expand).collect::<Result<_, _>>()?,
            env: self
                .env
                .iter()
                .map(|(name, value)| Ok((name.clone(), expand(value)?)))
                .collect::<Result<_, Error>>()?,
        })
    }
}

pub(super) struct Process {
    child: Child,
    #[cfg(windows)]
    job: job::Job,
}

pub(super) fn start(
    config: &StdioConfig,
    workspace: &Path,
    plugin: Option<&Plugin>,
) -> Result<(Process, BufReader<ChildStdout>, ChildStdin), Error> {
    let config = config.launch_config(plugin)?;
    let mut command =
        tools::child_command(Path::new(&config.command), env::var("HOME").ok().as_deref());
    command
        .args(config.args)
        .envs(config.env)
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    let job = {
        let job = job::Job::strict()
            .ok_or_else(|| Error::Failed("Could not create MCP server job".into()))?;
        job::suspended_without_window(&mut command);
        job
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    #[cfg(windows)]
    if let Err(reason) = job.start(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::Failed(reason));
    }
    let reader = BufReader::new(child.stdout.take().unwrap());
    let writer = child.stdin.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let process = Process {
        child,
        #[cfg(windows)]
        job,
    };
    thread::Builder::new().spawn(move || {
        let _ = io::copy(&mut stderr, &mut io::sink());
    })?;
    Ok((process, reader, writer))
}

impl Process {
    fn wait_until(&mut self, deadline: Instant) {
        while let Ok(None) = self.child.try_wait() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            thread::sleep(remaining.min(Duration::from_millis(10)));
        }
    }

    pub(super) fn end_tree(&self) {
        #[cfg(windows)]
        self.job.end();
        #[cfg(unix)]
        // SAFETY: process_group(0) gave the peer its own group with its PID as group ID.
        unsafe {
            libc::killpg(self.child.id() as libc::pid_t, libc::SIGKILL);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.wait_until(Instant::now() + Duration::from_millis(300));
        // The peer may have exited on EOF and left a descendant running.
        self.end_tree();
        self.wait_until(Instant::now() + Duration::from_millis(600));
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::io::{self, Write};
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::{Duration, Instant};

    use serde_json::{json, Value};

    use super::*;
    use crate::adapters::output::{mcp::Peer, process, profile::tests::Scratch};

    #[test]
    fn configuration_expands_arguments_and_environment() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/protocols/mcp-stdio-environment-print.json"
        ))
        .unwrap();
        let probe = &fixture["peer"]["config"]["mcpServers"]["probe"];
        let config = StdioConfig {
            command: "${PROBE_VAR}/server".into(),
            args: serde_json::from_value(probe["args"].clone()).unwrap(),
            env: serde_json::from_value(probe["env"].clone()).unwrap(),
        };
        let expanded = config
            .expanded(|name| {
                fixture["comparatorEnvironment"][name]
                    .as_str()
                    .map(String::from)
            })
            .unwrap();
        assert_eq!(expanded.command, "alpha/server");
        assert_eq!(expanded.args[3..], ["alpha", "fallback"]);
        assert_eq!(expanded.env["PROBE_ENV"], "alpha");
    }

    fn server(mode: &str) -> StdioConfig {
        StdioConfig {
            command: env::current_exe().unwrap().to_str().unwrap().into(),
            args: vec![
                "--exact".into(),
                concat!(module_path!(), "::child")
                    .split_once("::")
                    .unwrap()
                    .1
                    .into(),
                "--nocapture".into(),
                "--quiet".into(),
            ],
            env: [
                ("MCP_TEST_MODE".into(), mode.into()),
                ("HOME".into(), "configured".into()),
                ("ANTHROPIC_API_KEY".into(), "dummy".into()),
            ]
            .into(),
        }
    }

    #[test]
    fn missing_variable_prevents_start() {
        let scratch = Scratch::new("mcp-unset");
        let mut config = server("normal");
        config
            .env
            .insert("TEST".into(), "${RYUZI_MCP_TEST_UNSET}".into());
        let result = Peer::connect(&config, &scratch.0, None);
        assert!(matches!(result, Err(Error::Failed(s)) if s.contains("RYUZI_MCP_TEST_UNSET")));
        assert!(!scratch.0.join("started").exists());
    }

    #[cfg(windows)]
    fn check_window() {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetConsoleWindow() -> *mut std::ffi::c_void;
        }
        // SAFETY: GetConsoleWindow takes no arguments and returns a borrowed handle.
        assert!(unsafe { GetConsoleWindow() }.is_null());
    }

    // Re-enter just this test in Cargo's test executable. Its stdout is the peer's pipe.
    #[test]
    fn child() {
        let Ok(mode) = env::var("MCP_TEST_MODE") else {
            return;
        };
        #[cfg(windows)]
        check_window();
        if mode == "descendant" {
            thread::sleep(Duration::from_secs(5));
            return;
        }
        fs::write("started", std::process::id().to_string()).unwrap();
        io::stderr().write_all(&vec![b'x'; 256 * 1024]).unwrap();
        let mut descendant = None;
        for line in io::stdin().lines() {
            let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let id = &request["id"];
            let result = match request["method"].as_str().unwrap() {
                "server/discover" => json!({}),
                "initialize" => {
                    if mode == "stubborn" {
                        let config = server("descendant");
                        let mut cmd = Command::new(config.command);
                        #[cfg(windows)]
                        {
                            use std::os::windows::process::CommandExt;
                            cmd.creation_flags(0x08000000);
                        }
                        let child = cmd
                            .args(config.args)
                            .envs(config.env)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn()
                            .unwrap();
                        fs::write("descendant", child.id().to_string()).unwrap();
                        descendant = Some(child);
                    }
                    json!({"protocolVersion":if mode == "unsupported" {"1999-01-01"} else {"2025-11-25"},
                           "capabilities":{"tools":{}},"serverInfo":{"name":"test","version":"1"}})
                }
                "notifications/initialized" => continue,
                "tools/list" if mode == "stall" => {
                    fs::write("stalled", std::process::id().to_string()).unwrap();
                    thread::sleep(Duration::from_secs(10));
                    return;
                }
                "tools/list" if mode == "ready" => {
                    fs::write("ready", std::process::id().to_string()).unwrap();
                    json!({"tools":[]})
                }
                "tools/list" if mode.starts_with("offer:") => {
                    json!({"tools":[{"name":&mode[6..],"inputSchema":{}}]})
                }
                "tools/list" => json!({"tools":[]}),
                "tools/call" => {
                    json!({"content":[env::var("HOME").unwrap(), env::var_os("RYUZI_TEST_ROOT"),
                    env::var("ANTHROPIC_API_KEY").unwrap() == "dummy"]})
                }
                method => panic!("{method}"),
            };
            println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
        }
        fs::write("eof", "").unwrap();
        if let Some(mut child) = descendant {
            child.wait().unwrap();
        }
    }

    fn pid(scratch: &Scratch, file: &str) -> u32 {
        fs::read_to_string(scratch.0.join(file))
            .unwrap()
            .parse()
            .unwrap()
    }

    fn wait_for_peer(mut condition: impl FnMut() -> bool) {
        let limit = Instant::now() + Duration::from_secs(3);
        while !condition() {
            assert!(
                Instant::now() < limit,
                "peer did not reach the expected state"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn stalled_peer(scratch: &Scratch) -> u32 {
        let mut pid = None;
        wait_for_peer(|| {
            pid = fs::read_to_string(scratch.0.join("stalled"))
                .ok()
                .and_then(|text| text.parse().ok());
            pid.is_some()
        });
        let pid = pid.unwrap();
        assert!(!process::gone(pid));
        pid
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn mcp_poll_without_timer() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-no-timer");
        let deadline = Instant::now() + Duration::from_secs(2);
        // A stack larger than the user address space forces the timer spawn to fail.
        let (mut startup, _shutdown) = Startup::begin_until(
            vec![("slow".into(), server("stall"))],
            &scratch.0,
            deadline,
            thread::Builder::new().stack_size(1 << 60),
        );
        let pid = stalled_peer(&scratch);
        assert!(startup.poll().is_none());
        thread::sleep(
            deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(200),
        );
        assert!(!process::gone(pid));
        let (client, notices) = startup.poll().unwrap();
        assert!(client.peers.is_empty());
        assert_eq!(
            notices,
            [r#"MCP server "slow" failed: connection timed out after 30000ms."#]
        );
        wait_for_peer(|| process::gone(pid));
    }

    #[test]
    fn mcp_stop_waits_for_start() {
        use crate::adapters::output::mcp::{start_in_slot, stop, Slot};
        use std::sync::mpsc;
        let scratch = Scratch::new("mcp-stop");
        let workspace = scratch.0.clone();
        let slot = Slot::default();
        let worker = slot.clone();
        let (entered, starting) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let start = thread::spawn(move || {
            start_in_slot(&worker, Instant::now() + Duration::from_secs(5), || {
                let (process, reader, writer) = super::start(&server("normal"), &workspace, None)?;
                entered.send(process.child.id()).unwrap();
                resume.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok((process, (reader, writer)))
            })
        });
        let pid = starting.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!process::gone(pid));
        let (done, stopped) = mpsc::channel();
        let closer = thread::spawn(move || {
            stop(&slot);
            done.send(()).unwrap();
        });
        let early = stopped.recv_timeout(Duration::from_millis(150));
        release.send(()).unwrap();
        // Keep both pipes and the Process alive so neither EOF nor Drop can end the peer.
        let (process, _pipes) = start.join().unwrap().unwrap();
        closer.join().unwrap();
        assert_eq!(early, Err(mpsc::RecvTimeoutError::Timeout));
        let mut process = std::sync::Arc::try_unwrap(process).ok().unwrap();
        wait_for_peer(|| process.child.try_wait().unwrap().is_some());
        assert!(process::gone(pid));
    }

    #[test]
    fn mcp_shutdown_ends_stalled_peer() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-shutdown");
        let (_startup, shutdown) =
            Startup::begin(vec![("slow".into(), server("stall"))], &scratch.0);
        let pid = stalled_peer(&scratch);
        drop(shutdown);
        wait_for_peer(|| process::gone(pid));
    }

    #[test]
    fn mcp_deadline_without_poll() {
        use crate::adapters::output::mcp::Startup;
        let scratch = Scratch::new("mcp-deadline");
        let deadline = Instant::now() + Duration::from_secs(2);
        let (mut startup, _shutdown) = Startup::begin_until(
            vec![
                ("slow".into(), server("stall")),
                ("fast".into(), server("ready")),
            ],
            &scratch.0,
            deadline,
            thread::Builder::new(),
        );
        thread::sleep(
            deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(400),
        );
        assert!(process::gone(pid(&scratch, "stalled")));
        assert!(!process::gone(pid(&scratch, "ready")));
        let (client, notices) = startup.poll().unwrap();
        assert_eq!(
            notices,
            [r#"MCP server "slow" failed: connection timed out after 30000ms."#]
        );
        assert!(client.peers.contains_key("fast"));
    }

    #[test]
    fn mcp_plain_prefix_wins_in_either_order() {
        use crate::adapters::output::mcp::Client;
        for names in [["plugin:x:y", "plugin_x_y"], ["plugin_x_y", "plugin:x:y"]] {
            let winner = Scratch::new("mcp-prefix");
            let loser = Scratch::new("mcp-prefix-loser");
            let mut notices = Vec::new();
            let entries = names.into_iter().map(|name| {
                let workspace = if name == "plugin_x_y" {
                    &winner.0
                } else {
                    &loser.0
                };
                (
                    name.to_string(),
                    "dynamic",
                    Some(move || Peer::connect(&server("offer:echo"), workspace, None)),
                )
            });
            let client = Client::assemble(entries, "cli", &mut notices);
            assert!(client.peers.contains_key("plugin_x_y"));
            assert!(!client.peers.contains_key("plugin:x:y"));
            assert!(winner.0.join("started").exists());
            assert!(!loser.0.join("started").exists());
        }
    }

    #[test]
    fn mcp_first_server_owns_a_colliding_full_name() {
        use crate::adapters::output::mcp::Client;
        use crate::application::tools::mcp::Mcp;

        let scratch = Scratch::new("mcp-collision");
        let mut notices = Vec::new();
        let mut client = Client::start(
            Default::default(),
            vec![
                ("a".into(), server("offer:b__c")),
                ("a__b".into(), server("offer:c")),
            ],
            vec![],
            &scratch.0,
            "cli",
            &mut notices,
        );
        let servers = client.servers();
        assert_eq!(servers[0].tools[0].name, "b__c");
        assert!(servers[1].display_name.is_some());
        assert!(servers[1].tools.is_empty());
        let call = crate::domain::action::ToolUse {
            id: "test".into(),
            name: "mcp__a__b__c".into(),
            input: Default::default(),
        };
        assert!(client.call("a", "b__c", &call).is_ok());
        assert!(client.call("a__b", "c", &call).is_err());
        assert_eq!(
            notices,
            [
                r#"MCP tool "c" of server "a__b" is not offered: "mcp__a__b__c" is already a tool of "a"."#
            ]
        );
    }

    #[test]
    fn close_delivers_eof_to_a_hidden_peer_in_the_workspace() {
        let scratch = Scratch::new("mcp-close");
        let (mut peer, tools) = Peer::connect(&server("normal"), &scratch.0, None).unwrap();
        assert_eq!(peer.info.name, "test");
        assert!(tools.is_empty());
        let result = peer.call_tool("env", json!({}), "t").unwrap();
        assert_eq!(
            json!(result.content),
            json!(["configured", env::var_os("RYUZI_TEST_ROOT"), true])
        );
        peer.close();
        assert!(scratch.0.join("eof").exists());
        assert!(process::gone(pid(&scratch, "started")));
    }

    #[test]
    fn rejected_connection_also_closes_stdin() {
        let scratch = Scratch::new("mcp-rejected");
        assert!(Peer::connect(&server("unsupported"), &scratch.0, None).is_err());
        assert!(scratch.0.join("eof").exists());
        assert!(process::gone(pid(&scratch, "started")));
    }

    #[test]
    fn drop_ends_a_peer_and_its_descendant_after_the_eof_grace_period() {
        let scratch = Scratch::new("mcp-drop");
        let (peer, _) = Peer::connect(&server("stubborn"), &scratch.0, None).unwrap();
        let parent = pid(&scratch, "started");
        let descendant = pid(&scratch, "descendant");
        assert!(!process::gone(parent) && !process::gone(descendant));
        let start = Instant::now();
        drop(peer);
        let elapsed = start.elapsed();
        assert!(scratch.0.join("eof").exists());
        assert!(process::gone(parent) && process::gone(descendant));
        assert!(
            (Duration::from_millis(300)..=Duration::from_millis(900)).contains(&elapsed),
            "{elapsed:?}"
        );
    }
}
