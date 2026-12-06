use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::process::{self, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

struct FixtureRoot(PathBuf);

impl Drop for FixtureRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs the packaged binary as the S1 fixtures were measured: piped stdin at EOF, a scrubbed
/// environment and fresh workspace, profile and temporary directories. Fails if any of those
/// directories gained an entry.
pub fn run_in_fresh_pipe<S: AsRef<OsStr>>(args: &[S]) -> Output {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let path = env::temp_dir().join(format!("ryuzi-cli-{}-{run}-{nonce}", process::id()));
    fs::create_dir(&path).unwrap();
    let root = FixtureRoot(path);
    let [workspace, home, config, local, roaming, temp] =
        ["workspace", "home", "config", "local", "roaming", "temp"].map(|name| {
            let path = root.0.join(name);
            fs::create_dir(&path).unwrap();
            path
        });

    let mut cli = Command::new(env!("CARGO_BIN_EXE_ryuzi"));
    cli.args(args)
        .current_dir(&workspace)
        .stdin(Stdio::piped())
        .env_clear()
        .env("NO_COLOR", "1")
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("XDG_CONFIG_HOME", &config)
        .env("LOCALAPPDATA", &local)
        .env("APPDATA", &roaming)
        .env("TEMP", &temp)
        .env("TMP", &temp)
        .env("TMPDIR", &temp);
    if let Some(system_root) = env::var_os("SystemRoot") {
        cli.env("SystemRoot", system_root);
    }
    let output = cli
        .output()
        .expect("launch the packaged binary with piped EOF");

    for dir in [workspace, home, config, local, roaming, temp] {
        assert!(
            fs::read_dir(&dir).unwrap().next().is_none(),
            "{dir:?} was modified"
        );
    }
    output
}
