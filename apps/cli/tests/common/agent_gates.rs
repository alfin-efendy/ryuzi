//! Gates for the print and tool-loop replays. The mock waits on a file. Open
//! it only after the other requests arrive or the CLI logs the required state.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub struct Gates<'a> {
    root: &'a Path,
    names: Vec<String>,
}

impl<'a> Gates<'a> {
    pub fn prepare(root: &'a Path, scripts: &mut [String]) -> Self {
        let mut names = Vec::new();
        for script in scripts {
            if let Some(name) = script
                .lines()
                .find_map(|line| line.strip_prefix("@hold {gates}/"))
            {
                names.push(name.to_owned());
                *script = script.replace("{gates}", &root.to_string_lossy());
            }
        }
        Self { root, names }
    }

    pub fn run<T>(self, command: &mut Command, run: impl FnOnce(&mut Command) -> T) -> T {
        if self.names.is_empty() {
            return run(command);
        }
        command
            .arg("--debug-file")
            .arg(self.root.join("engine.log"));
        std::thread::scope(|scope| {
            let (done, finished) = mpsc::channel();
            let opener = scope.spawn(move || self.open(finished));
            let output = run(command);
            drop(done);
            opener.join().unwrap();
            output
        })
    }

    fn open(mut self, finished: mpsc::Receiver<()>) {
        let mut start = None;
        while !self.names.is_empty() {
            let log = fs::read_to_string(self.root.join("engine.log")).unwrap_or_default();
            let mock = fs::read_to_string(self.root.join("mock.jsonl")).unwrap_or_default();
            let held = mock.matches(r#""type":"held""#).count();
            let ends = log.matches("[engine] background sub-agent ended").count();
            let waiting = log.contains("[engine] waiting for background tasks");
            self.names.retain(|name| {
                let ready = match name.as_str() {
                    "waiting" => waiting,
                    "both" => held >= 2,
                    "both-waiting" => held >= 2 && waiting,
                    "second-turn" => log.contains("[engine] turn 2 end"),
                    "read-request" => held >= 3,
                    "one-end" => ends >= 1,
                    "two-ends" => ends >= 2,
                    _ => panic!("unknown gate: {name}"),
                };
                if ready {
                    fs::write(self.root.join(name), "").unwrap();
                }
                !ready
            });
            if self.names.is_empty() {
                return;
            }
            if held > 0
                && start.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(60)
            {
                // Let the test collect its process even if the expected order never came.
                for name in &self.names {
                    fs::write(self.root.join(name), "").unwrap();
                }
                panic!("never reached {:?}", self.names);
            }
            if finished.recv_timeout(Duration::from_millis(10))
                == Err(mpsc::RecvTimeoutError::Disconnected)
            {
                panic!("process ended before {:?}", self.names);
            }
        }
    }
}
