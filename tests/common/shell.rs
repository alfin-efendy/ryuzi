//! Interactive launches of the packaged binary on a Windows pseudo console, driven through
//! `tools/conpty-capture` (seam S2), and the profile and workspace effects they leave (S4).
//!
//! Every launch runs in probe directories outside the account's home directory: under
//! `RYUZI_TEST_ROOT` when it is set, and otherwise under `ryuzi-tests` at the root of the drive
//! that holds this package. Nothing between a probe and the drive root may hold `AGENTS.md`,
//! `.ryuzi`, `.ryuzi.json` or `.git`. `HTTPS_PROXY` and `HTTP_PROXY` point at the stand-in
//! below unless `RYUZI_TEST_PROXY` names another loopback address.

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use super::json::{quote, Json};

/// Ryuzi's own logo as the composer header draws it on rows 1 to 3: nine cells of art and one
/// space, so that `{logo} ` in a fixture row takes the eleven cells before the text.
pub const LOGO: [&str; 3] = ["  █▀▀▄    ", "  █▀█     ", "  ▀  ▀    "];

/// The product identity that replaces the comparator's in fixture rows (ADR 0001).
pub const PRODUCT: &str = "Ryuzi";
pub const COMMAND: &str = "ryuzi";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What every launch that reaches the shell leaves in the temporary directory: one empty
/// directory, the comparator's `claude/` under Ryuzi's name (ADR 0004, ADR 0015).
pub const TEMPORARY: [&str; 1] = ["ryuzi"];

/// A launch step for the harness, as a JSON object.
pub struct Step(String);

/// Waits until `text` is visible, then lets the output settle.
pub fn wait_for(label: &str, text: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitFor": {}, "timeoutMs": 20000, "required": true}}"#,
        quote(label),
        quote(text)
    ))
}

/// Sends keys such as `Down`, `Enter`, `Esc` or `Ctrl+C`, then lets the output settle.
pub fn keys(label: &str, names: &[&str]) -> Step {
    let names: Vec<String> = names.iter().map(|name| quote(name)).collect();
    Step(format!(
        r#"{{"label": {}, "keys": [{}]}}"#,
        quote(label),
        names.join(", ")
    ))
}

/// Waits for the program to exit.
pub fn wait_exit(label: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitExit": true, "timeoutMs": 15000, "required": true}}"#,
        quote(label)
    ))
}

/// Fresh home, profile, temporary and workspace directories for a series of launches, and a
/// loopback listener that stands in for the Provider and the proxy. Removed when dropped.
pub struct Probe {
    root: PathBuf,
    pub home: PathBuf,
    pub profile: PathBuf,
    pub temp: PathBuf,
    stand_in: TcpListener,
}

impl Probe {
    pub fn new() -> Probe {
        static PROBES: AtomicUsize = AtomicUsize::new(0);
        let base = probe_base();
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let probe = PROBES.fetch_add(1, Ordering::Relaxed);
        let root = base.join(format!("p{}-{probe}-{nonce}", process::id()));
        fs::create_dir_all(&root).unwrap();
        let stand_in = TcpListener::bind("127.0.0.1:0").unwrap();
        stand_in.set_nonblocking(true).unwrap();
        let probe = Probe {
            home: root.join("home"),
            profile: root.join("profile"),
            temp: root.join("temp"),
            root,
            stand_in,
        };
        for dir in [&probe.home, &probe.profile, &probe.temp] {
            fs::create_dir(dir).unwrap();
        }
        probe
    }

    /// Creates a directory, relative to the probe root, and returns its path.
    pub fn dir(&self, relative: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(&path).unwrap();
        path
    }

    /// Creates a directory whose absolute path is exactly `length` characters long.
    pub fn dir_of_length(&self, length: usize) -> PathBuf {
        let prefix = self.root.join("w").to_string_lossy().len();
        assert!(length > prefix, "the probe root is too long for {length}");
        let name = format!("w{}", "x".repeat(length - prefix));
        let path = self.dir(&name);
        assert_eq!(path.to_string_lossy().chars().count(), length);
        path
    }

    /// Writes the global state file with completed onboarding and the given trusted
    /// workspaces, and returns its bytes.
    pub fn seed_profile(&self, trusted: &[&Path]) -> Vec<u8> {
        let projects: Vec<String> = trusted
            .iter()
            .map(|path| {
                format!(
                    "    {}: {{\n      \"hasTrustDialogAccepted\": true\n    }}",
                    quote(&forward(path))
                )
            })
            .collect();
        let text = format!(
            "{{\n  \"hasCompletedOnboarding\": true,\n  \"projects\": {{\n{}\n  }}\n}}\n",
            projects.join(",\n")
        );
        fs::write(self.global_state_path(), &text).unwrap();
        text.into_bytes()
    }

    pub fn global_state_path(&self) -> PathBuf {
        self.profile.join(".ryuzi.json")
    }

    pub fn global_state(&self) -> Json {
        Json::parse(&fs::read_to_string(self.global_state_path()).unwrap())
    }

    /// The workspace keys of the global state file's `projects` object whose entry records
    /// an accepted trust dialog.
    pub fn trusted_projects(&self) -> Vec<String> {
        let state = self.global_state();
        let Some(Json::Object(projects)) = state.get("projects") else {
            return Vec::new();
        };
        projects
            .iter()
            .filter(|(_, entry)| entry.get("hasTrustDialogAccepted") == Some(&Json::Bool(true)))
            .map(|(key, _)| key.clone())
            .collect()
    }

    /// Runs the packaged binary with no arguments in `cwd` on a pseudo console of `size`
    /// (columns, rows).
    pub fn launch(&self, cwd: &Path, size: (usize, usize), steps: &[Step]) -> Capture {
        self.run(env!("CARGO_BIN_EXE_ryuzi"), &[], cwd, size, steps)
    }

    /// Runs the packaged binary under `cmd.exe` after 45 shell lines, as
    /// fixtures/terminal/trust-decline.json measured: cmd returns the program's status.
    pub fn launch_under_cmd(&self, cwd: &Path, size: (usize, usize), steps: &[Step]) -> Capture {
        let system_root = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let cmd = format!(r"{system_root}\System32\cmd.exe");
        let line = format!(
            "(for /L %i in (1,1,45) do @echo shell-line-%i) & {}",
            env!("CARGO_BIN_EXE_ryuzi").replace('/', "\\")
        );
        self.run(&cmd, &["/d", "/s", "/c", &line], cwd, size, steps)
    }

    /// Runs the packaged binary with no arguments in `cwd`, with stdin, stdout and stderr piped
    /// and stdin at EOF.
    pub fn run_piped(&self, cwd: &Path) -> Output {
        let mut binary = Command::new(env!("CARGO_BIN_EXE_ryuzi"));
        binary.current_dir(cwd).env_clear().envs(self.environment());
        for name in [
            "SystemRoot",
            "windir",
            "SystemDrive",
            "ComSpec",
            "PATHEXT",
            "OS",
        ] {
            if let Some(value) = env::var_os(name) {
                binary.env(name, value);
            }
        }
        binary
            .stdin(Stdio::piped())
            .output()
            .expect("launch the packaged binary with piped EOF")
    }

    /// The scrubbed environment of every launch, pointing at the probe's directories.
    fn environment(&self) -> Vec<(&'static str, String)> {
        let stand_in = format!("http://{}", self.stand_in.local_addr().unwrap());
        // A runner that guards the machine with its own refusing proxy names it here.
        let proxy = env::var("RYUZI_TEST_PROXY").unwrap_or_else(|_| stand_in.clone());
        let path = |dir: &Path| dir.to_string_lossy().into_owned();
        vec![
            ("PATH", r"C:\Windows\System32;C:\Windows".to_string()),
            ("WT_SESSION", "0c02f1c0-0000-4000-8000-0000000002f2".into()),
            ("NO_COLOR", "1".into()),
            ("DISABLE_TELEMETRY", "1".into()),
            ("DISABLE_AUTOUPDATER", "1".into()),
            ("RYUZI_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
            ("RYUZI_CONFIG_DIR", path(&self.profile)),
            ("USERPROFILE", path(&self.home)),
            ("HOME", path(&self.home)),
            ("APPDATA", path(&self.home.join(r"AppData\Roaming"))),
            ("LOCALAPPDATA", path(&self.home.join(r"AppData\Local"))),
            ("TEMP", path(&self.temp)),
            ("TMP", path(&self.temp)),
            (
                "ANTHROPIC_API_KEY",
                "sk-ant-api03-p02-dummy-key-0000-NOT-REAL-abcdefghijklmnop0123456789".into(),
            ),
            ("ANTHROPIC_BASE_URL", stand_in),
            ("HTTPS_PROXY", proxy.clone()),
            ("HTTP_PROXY", proxy),
            ("NO_PROXY", "127.0.0.1,localhost".into()),
        ]
    }

    fn run(
        &self,
        executable: &str,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
    ) -> Capture {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let path = |dir: &Path| dir.to_string_lossy().into_owned();
        let env: Vec<String> = self
            .environment()
            .iter()
            .map(|(name, value)| format!("{}: {}", quote(name), quote(value)))
            .collect();
        let args: Vec<String> = args.iter().map(|arg| quote(arg)).collect();
        let steps: Vec<&str> = steps.iter().map(|step| step.0.as_str()).collect();
        let scenario = format!(
            r#"{{"executable": {executable}, "args": [{args}], "cwd": {cwd},
"inheritEnv": ["SystemRoot", "windir", "SystemDrive", "ComSpec", "PATHEXT", "OS"],
"env": {{{env}}}, "size": {{"columns": {columns}, "rows": {rows}}}, "scrollback": 5000,
"replies": "none", "steps": [{steps}]}}"#,
            executable = quote(executable),
            args = args.join(", "),
            cwd = quote(&path(cwd)),
            env = env.join(", "),
            columns = size.0,
            rows = size.1,
            steps = steps.join(",\n"),
        );
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let harness = self.root.join(format!("harness-{run}"));
        fs::create_dir(&harness).unwrap();
        let scenario_path = harness.join("scenario.json");
        fs::write(&scenario_path, scenario).unwrap();
        let out = harness.join("capture");
        let status = Command::new(conpty_capture())
            .arg(&scenario_path)
            .arg(&out)
            .status()
            .expect("run conpty-capture");
        assert!(status.success(), "conpty-capture failed: {status}");
        let read = |name: &str| fs::read_to_string(out.join(name)).unwrap();
        let capture = Capture {
            result: Json::parse(&read("result.json")),
            records: read("steps.jsonl").lines().map(Json::parse).collect(),
        };
        let failures = capture.result["stepFailures"].array();
        assert!(failures.is_empty(), "steps failed: {failures:?}");
        assert!(
            !capture.result["exit"]["terminatedByHarness"].bool(),
            "the program did not exit by itself"
        );
        capture
    }

    /// Fails if the stand-in for the Provider and the proxy received a connection.
    pub fn assert_no_provider_request(&self) {
        match self.stand_in.accept() {
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Ok((_, peer)) => panic!("a connection reached the Provider stand-in from {peer}"),
            Err(error) => panic!("accept: {error}"),
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// What the harness recorded for one launch.
pub struct Capture {
    pub result: Json,
    records: Vec<Json>,
}

impl Capture {
    /// The screen after the step with this label settled.
    pub fn screen(&self, label: &str) -> &Json {
        let record = self
            .records
            .iter()
            .find(|record| record["label"].str() == label)
            .unwrap_or_else(|| panic!("no step {label}"));
        &record["screen"]
    }

    /// Every recorded screen, in order, including the two taken after exit.
    pub fn screens(&self) -> impl Iterator<Item = &Json> {
        self.records.iter().map(|record| &record["screen"])
    }

    pub fn exit_code(&self) -> i64 {
        self.result["exit"]["code"].integer()
    }

    /// The main screen's scrollback and grid at the end, without trailing blank rows.
    pub fn transcript(&self) -> Vec<String> {
        let mut lines = self.result["mainTranscript"].strings();
        while lines.last().is_some_and(|line| line.trim_end().is_empty()) {
            lines.pop();
        }
        lines
    }
}

/// The text of a screen row, without trailing spaces.
pub fn row(screen: &Json, index: usize) -> String {
    screen["rows"][index].str().trim_end_matches(' ').to_owned()
}

/// Compares the listed rows and requires every other row to be blank.
pub fn assert_screen(screen: &Json, expected: &[(usize, String)], context: &str) {
    let rows = screen["rows"].array().len();
    for index in 0..rows {
        let want = expected
            .iter()
            .find(|(row, _)| *row == index)
            .map_or("", |(_, text)| text.trim_end_matches(' '));
        assert_eq!(row(screen, index), want, "{context}: row {index}");
    }
}

/// Compares the listed rows only.
pub fn assert_rows(screen: &Json, expected: &[(usize, String)], context: &str) {
    for (index, text) in expected {
        assert_eq!(
            row(screen, *index),
            text.trim_end_matches(' '),
            "{context}: row {index}"
        );
    }
}

/// A fixture's `{"row": "text"}` object as row indices and texts, with the product identity
/// substituted.
pub fn fixture_rows(rows: &Json, columns: usize, workspace: &str) -> Vec<(usize, String)> {
    let Json::Object(members) = rows else {
        panic!("rows is not an object: {rows:?}")
    };
    members
        .iter()
        .map(|(row, text)| {
            (
                row.parse().unwrap(),
                substitute(text.str(), columns, workspace),
            )
        })
        .collect()
}

/// Replaces the comparator's identity placeholders with Ryuzi's (ADR 0001), the full-width
/// rule and the workspace path.
pub fn substitute(text: &str, columns: usize, workspace: &str) -> String {
    text.replace("{productName}", PRODUCT)
        .replace("{assistantName}", PRODUCT)
        .replace("{command}", COMMAND)
        .replace("{version}", VERSION)
        .replace("{ruleFullWidth}", &"─".repeat(columns))
        .replace("{workspace}", workspace)
}

/// A composer header row (1 to 3) with Ryuzi's logo in place of `{logo}`.
pub fn header_row(row: usize, text: &str, columns: usize, workspace: &str) -> String {
    substitute(text, columns, workspace).replace("{logo}", LOGO[row - 1])
}

/// The modes the shell keeps set while it runs, on top of the console host's own.
pub fn assert_shell_modes(screen: &Json, alternate: bool, context: &str) {
    let modes = &screen["modes"];
    assert_eq!(modes["alternateScreen"].bool(), alternate, "{context}");
    assert!(modes["bracketedPaste"].bool(), "{context}: bracketed paste");
    assert!(modes["focusReporting"].bool(), "{context}: focus reporting");
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[5]"), "{context}");
    assert_eq!(modes["modifyOtherKeys"], Json::parse("[4, 2]"), "{context}");
    assert_eq!(
        modes["otherDecModes"]["2031"],
        Json::Bool(true),
        "{context}"
    );
    let mouse = if alternate {
        "[1000, 1002, 1003, 1006]"
    } else {
        "[]"
    };
    assert_eq!(modes["mouse"], Json::parse(mouse), "{context}: mouse");
    assert!(!modes["cursorVisible"].bool(), "{context}: cursor shown");
}

/// The modes after a clean exit, as fixtures/terminal/first-run-120x40.json and
/// trust-decline.json record them: everything the shell set is reset except focus reporting,
/// the cursor is shown and the title is cleared.
pub fn assert_restored(screen: &Json, context: &str) {
    let modes = &screen["modes"];
    assert_eq!(screen["buffer"].str(), "main", "{context}");
    assert!(!modes["alternateScreen"].bool(), "{context}");
    assert!(
        !modes["bracketedPaste"].bool(),
        "{context}: bracketed paste"
    );
    assert!(modes["focusReporting"].bool(), "{context}: focus reporting");
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[]"), "{context}");
    assert_eq!(modes["modifyOtherKeys"], Json::parse("[4]"), "{context}");
    assert_eq!(
        modes["otherDecModes"]["2031"],
        Json::Bool(false),
        "{context}"
    );
    assert_eq!(modes["mouse"], Json::parse("[]"), "{context}: mouse");
    assert!(modes["cursorVisible"].bool(), "{context}: cursor hidden");
    assert!(
        screen["cursor"]["visible"].bool(),
        "{context}: cursor hidden"
    );
    assert_eq!(screen["title"].str(), "", "{context}: title");
}

/// The entries of a directory tree, relative to it, with forward slashes, sorted.
pub fn tree(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            out.push(forward(path.strip_prefix(base).unwrap()));
            if path.is_dir() {
                walk(base, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// A path with forward slashes, as the global state file keys workspaces.
pub fn forward(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The directory that holds this run's probes, checked to lie outside the account's home and
/// below no project or profile marker.
fn probe_base() -> PathBuf {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        let base = env::var_os("RYUZI_TEST_ROOT").map_or_else(
            || {
                let drive = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .ancestors()
                    .last()
                    .unwrap()
                    .to_path_buf();
                drive.join("ryuzi-tests")
            },
            PathBuf::from,
        );
        fs::create_dir_all(&base).unwrap();
        let base = base.canonicalize().unwrap();
        if let Some(home) =
            env::var_os("USERPROFILE").and_then(|h| Path::new(&h).canonicalize().ok())
        {
            assert!(
                !base.starts_with(&home),
                "{base:?} lies in the home directory; set RYUZI_TEST_ROOT elsewhere"
            );
        }
        for dir in base.ancestors() {
            for marker in ["AGENTS.md", ".ryuzi", ".ryuzi.json", ".git"] {
                assert!(
                    !dir.join(marker).exists(),
                    "{dir:?} holds {marker}; set RYUZI_TEST_ROOT elsewhere"
                );
            }
        }
        // `canonicalize` adds the verbatim prefix, which the program never sees in its cwd.
        PathBuf::from(base.to_string_lossy().trim_start_matches(r"\\?\"))
    })
    .clone()
}

/// Builds `tools/conpty-capture` into its own target directory once per test run.
fn conpty_capture() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/conpty-capture");
        let target = package.join("target");
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .args(["build", "--release", "--locked", "--manifest-path"])
            .arg(package.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .expect("run cargo to build conpty-capture");
        assert!(status.success(), "building conpty-capture failed: {status}");
        target.join("release/conpty-capture.exe")
    })
}
