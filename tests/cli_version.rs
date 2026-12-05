use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{self, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

struct FixtureRoot(PathBuf);

impl Drop for FixtureRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn root_version_in_a_fresh_pipe() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = env::temp_dir().join(format!("ryuzi-version-{}-{nonce}", process::id()));
    fs::create_dir(&path).unwrap();
    let root = FixtureRoot(path);
    let [workspace, home, config, local, roaming, temp] =
        ["workspace", "home", "config", "local", "roaming", "temp"].map(|name| {
            let path = root.0.join(name);
            fs::create_dir(&path).unwrap();
            path
        });

    let mut cli = Command::new(env!("CARGO_BIN_EXE_ryuzi"));
    cli.arg("--version")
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

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {:?}",
        output.stderr
    );
    // The version field belongs to this package. The remaining bytes come from the measured contract.
    let expected = format!("{} (Ryuzi)\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(output.stdout, expected.as_bytes());
    for dir in [workspace, home, config, local, roaming, temp] {
        assert!(
            fs::read_dir(&dir).unwrap().next().is_none(),
            "{dir:?} was modified"
        );
    }
}
