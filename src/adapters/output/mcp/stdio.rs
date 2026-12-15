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
        let job = job::Job::new();
        if job.handle() == 0 {
            return Err(Error::Failed("Could not create MCP server job".into()));
        }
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
}

impl Drop for Process {
    fn drop(&mut self) {
        self.wait_until(Instant::now() + Duration::from_millis(300));
        // The peer may have exited on EOF and left a descendant running.
        #[cfg(windows)]
        self.job.end();
        #[cfg(unix)]
        // SAFETY: process_group(0) gave the peer its own group with its PID as group ID.
        unsafe {
            libc::killpg(self.child.id() as libc::pid_t, libc::SIGKILL);
        }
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

    #[test]
    fn close_delivers_eof_to_a_hidden_peer_in_the_workspace() {
        let scratch = Scratch::new("mcp-close");
        let mut peer = Peer::connect(&server("normal"), &scratch.0, None).unwrap();
        assert_eq!(peer.info.name, "test");
        assert!(peer.list_tools().unwrap().is_empty());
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
        let peer = Peer::connect(&server("stubborn"), &scratch.0, None).unwrap();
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
