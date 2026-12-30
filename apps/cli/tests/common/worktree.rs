//! A shell in a repository with a worktree: the recorded cases of the worktree fixtures in
//! tests/fixtures/background, each with its own profile, repository and mock.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::mock::{text_script, tool_use_script, MockProvider};
use super::shell::{keys, keys_apart, row, text, Capture, Probe, Step};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The recorded words of ExitWorktree's two refusals; Ryuzi's own follow them (ADR 0025).
const REFUSED: [&str; 2] = [
    "No-op: there is no active EnterWorktree session to exit.",
    "Removing will discard this work permanently.",
];
/// The last row of a running command.
pub const RUNNING: &str = "(ctrl+b to run in background)";

fn git_folder() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

/// A PATH with git and what Windows has.
pub fn git_path() -> String {
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{system}\System32;{system};{}", git_folder().display())
}

/// Has the folder at `path`, all that is in it and what git keeps about it count as last changed
/// `days` days ago. What a link in it leads to stays as it is.
pub fn age(path: &Path, days: u64) {
    use std::os::windows::fs::OpenOptionsExt;
    let at = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
    let mut paths = vec![path.to_owned()];
    if let Ok(file) = std::fs::read_to_string(path.join(".git")) {
        paths.extend(file.strip_prefix("gitdir: ").map(|own| own.trim().into()));
    }
    while let Some(path) = paths.pop() {
        if std::fs::symlink_metadata(&path).unwrap().is_dir() {
            let entries = std::fs::read_dir(&path).unwrap();
            paths.extend(entries.map(|entry| entry.unwrap().path()));
        }
        // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS, which opens a folder, with
        // FILE_FLAG_OPEN_REPARSE_POINT, which opens a link itself.
        let mut options = std::fs::File::options();
        let options = options.access_mode(0x100).custom_flags(0x0220_0000);
        options.open(&path).unwrap().set_modified(at).unwrap();
    }
}

/// One recorded case, in a run root as long as the recording's: a git repository with one commit
/// and the mock with the case's replies.
pub struct Bench {
    pub probe: Probe,
    pub run: PathBuf,
    pub ws: PathBuf,
    pub mock: MockProvider,
    pub case: Value,
}

impl Bench {
    /// The case `name` of the recording `fixture` in tests/fixtures/background.
    pub fn new(fixture: &str, name: &str) -> Bench {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/background")
            .join(fixture);
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let case = fixture["cases"][name].clone();
        let probe = Probe::new();
        let run = probe.dir_of_length(case["runPathCells"].as_u64().unwrap() as usize);
        let ws = run.join("ws");
        std::fs::create_dir(&ws).unwrap();
        probe.seed_profile(&[&ws]);
        if let Some(settings) = case.get("userSettings") {
            probe.write_settings(&settings.to_string());
        }
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        let queue = case["queue"].as_array().unwrap().iter().enumerate();
        for (n, reply) in queue {
            let message = format!("msg_{n}");
            let script = match reply.get("toolUse") {
                Some(call) => {
                    let input = in_run(call["input"].clone(), &run).to_string();
                    let [id, name] = ["id", "name"].map(|key| call[key].as_str().unwrap());
                    tool_use_script(&message, id, name, &input)
                }
                None => text_script(&message, reply["text"].as_str().unwrap()),
            };
            let path = root.join(format!("queue-{n}.sse"));
            std::fs::write(&path, script).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        let bench = Bench {
            probe,
            run,
            ws,
            mock,
            case,
        };
        bench.git(&["init", "-q", "-b", "main"]);
        bench.git(&["config", "user.name", "Probe"]);
        bench.git(&["config", "user.email", "probe@example.invalid"]);
        std::fs::write(bench.ws.join("README.md"), "probe\n").unwrap();
        bench.git(&["add", "README.md"]);
        bench.git(&["commit", "-q", "-m", "first"]);
        bench
    }

    /// git on the PATH behind the recording's egress guard: file remotes only, no prompt, an ssh
    /// command that fails, and no machine-wide settings.
    pub fn environment(&self) -> Vec<(&'static str, String)> {
        vec![
            ("PATH", git_path()),
            ("GIT_ALLOW_PROTOCOL", "file".into()),
            ("GIT_TERMINAL_PROMPT", "0".into()),
            ("GIT_SSH_COMMAND", "false".into()),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
        ]
    }

    pub fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let output = Command::new(git_folder().join("git.exe"))
            .args(args)
            .current_dir(dir)
            .envs(self.environment())
            .env("HOME", &self.probe.home)
            .env("USERPROFILE", &self.probe.home)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {args:?}: {error}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.ws, args)
    }

    /// The recorded arguments of a `launch`, with the Model.
    pub fn argv(&self, launch: &Value) -> Vec<String> {
        let argv = launch["argv"].as_array().unwrap().iter();
        let argv = argv.map(|arg| arg.as_str().unwrap());
        argv.chain(["--model", MODEL]).map(str::to_owned).collect()
    }

    pub fn launch(&self, args: &[String], steps: &[Step]) -> Capture {
        self.launch_with(args, steps, &[])
    }

    pub fn launch_with(
        &self,
        args: &[String],
        steps: &[Step],
        variables: &[(&'static str, String)],
    ) -> Capture {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut extra = self.environment();
        extra.extend_from_slice(variables);
        extra.push(("ANTHROPIC_BASE_URL", self.mock.base_url()));
        self.probe.launch_with(&args, &self.ws, SIZE, steps, &extra)
    }

    /// What the recording's `after` asks: the registered worktrees without their commits, the
    /// branches with their last commit's subject, and what each worktree's folder holds.
    pub fn assert_after(&self, after: &Value, context: &str) {
        let after = in_run(after.clone(), &self.run);
        let lines = |text: &str| -> Vec<Value> {
            let lines = text.lines().map(str::trim_end);
            lines.map(Value::from).collect()
        };
        let named = |list: &[Value]| -> Vec<Value> {
            let lines = list.iter().map(|line| line.as_str().unwrap());
            lines
                .filter(|line| !line.starts_with("HEAD "))
                .map(|line| {
                    let line = line.replace("locked claude session", "locked ryuzi session");
                    let pid = line.find(" (pid ").unwrap_or(line.len());
                    line[..pid].into()
                })
                .collect()
        };
        let list = lines(&self.git(&["worktree", "list", "--porcelain"]));
        let recorded = after["worktreeList"].as_array().unwrap();
        assert_eq!(
            named(&list),
            named(recorded),
            "{context}: git worktree list"
        );
        let format = "--format=%(refname:short) %(contents:subject)";
        let branches = lines(&self.git(&["for-each-ref", format, "refs/heads"]));
        assert_eq!(Value::from(branches), after["branches"], "{context}");

        let mut folders = serde_json::Map::new();
        let mut status = serde_json::Map::new();
        let managed = std::fs::read_dir(self.ws.join(r".ryuzi\worktrees"));
        for folder in managed.into_iter().flatten().map(Result::unwrap) {
            let entries = std::fs::read_dir(folder.path()).unwrap();
            let entries = entries.map(|entry| entry.unwrap().file_name());
            let mut entries: Vec<String> =
                entries.map(|name| name.into_string().unwrap()).collect();
            // In the recording's order, with the comparator's folder name.
            entries.sort_by_key(|name| name.replace(".ryuzi", ".claude"));
            let name = folder.file_name().into_string().unwrap();
            folders.insert(name.clone(), entries.into());
            if after.get("status").is_some() {
                let changes = self.git_in(&folder.path(), &["status", "--porcelain"]);
                status.insert(name, lines(&changes).into());
            }
        }
        assert_eq!(Value::from(folders), after["folders"], "{context}: folders");
        if let Some(recorded) = after.get("status") {
            assert_eq!(&Value::from(status), recorded, "{context}: changes");
        }
    }

    /// The recorded rows of `step` in Ryuzi's words and with this run's paths.
    pub fn rows(&self, step: &Value) -> Vec<String> {
        let recorded = step["rows"].as_object().expect("rows of its own");
        let height = recorded.keys().map(|at| at.parse::<usize>().unwrap() + 1);
        let mut rows = vec![String::new(); height.max().unwrap()];
        for (at, row) in recorded {
            rows[at.parse::<usize>().unwrap()] = row.as_str().unwrap().to_owned();
        }
        let rows = joined(rows).into_iter();
        rows.map(|row| in_run(row.into(), &self.run).as_str().unwrap().to_owned())
            .collect()
    }

    /// Compares the screen of `step`, whose recorded rows are `recorded`.
    pub fn compare(&self, capture: &Capture, step: &Value, recorded: &[String], context: &str) {
        let label = step["label"].as_str().unwrap();
        let screen = capture.screen(label);
        let shown = (0..SIZE.1).map(|index| row(screen, index)).collect();
        let mut shown = comparable(joined(shown));
        if label == "status" {
            // The other rows of /status are another test's.
            let folder = |rows: &[String]| -> Vec<String> {
                let start = rows.iter().position(|row| row.starts_with("  cwd:"));
                rows[start.expect("the folder")..][..1].to_vec()
            };
            assert_eq!(folder(&shown), folder(recorded), "{context}");
            return;
        }
        // The rows of a running command are another test's, and so is a question with the
        // choice of auto mode, which Ryuzi leaves out.
        let others = [RUNNING, "Yes, and switch to auto mode"];
        if (recorded.iter()).any(|row| others.iter().any(|text| row.contains(text))) {
            return;
        }
        let recorded = recorded
            .iter()
            .map(|row| match row.strip_prefix("claude ") {
                Some(resuming) => format!("ryuzi {resuming}"),
                None => row.clone(),
            });
        let mut recorded = comparable(recorded.collect());
        // A notice may break into another number of rows, and a reopened Session shows the
        // blocks of an earlier `!` command as they were sent.
        let sent = "❯ <bash-input>";
        if shown
            .iter()
            .any(|row| row.starts_with('∷') || row.starts_with(sent))
        {
            shown = as_typed(shown);
            for rows in [&mut shown, &mut recorded] {
                let first = rows.iter().position(|row| row.starts_with('❯'));
                rows.drain(..first.expect("a prompt"));
                rows.dedup_by(|row, above| row.is_empty() && above.is_empty());
            }
        }
        assert_eq!(shown, recorded, "{context}");
    }
}

/// `value` with the recording's run root as this run's, and Ryuzi's names of the folder and the
/// profile's variable.
pub fn in_run(value: Value, run: &Path) -> Value {
    let run = run.to_str().unwrap();
    let slashes = run.replace('\\', "/");
    let (drive, rest) = slashes.split_once(':').unwrap();
    let posix = format!("/{}{rest}", drive.to_lowercase());
    match value {
        Value::String(text) => text
            .replace("{run1}{run2}", run)
            .replace("{run}", run)
            .replace("{runSlash}", &slashes)
            .replace("{runPosix}", &posix)
            .replace(".claude", ".ryuzi")
            .replace("$CLAUDE_CONFIG_DIR", "$RYUZI_CONFIG_DIR")
            .into(),
        Value::Array(list) => list
            .into_iter()
            .map(|item| in_run(item, &run_path(run)))
            .collect(),
        Value::Object(members) => members
            .into_iter()
            .map(|(name, item)| (name, in_run(item, &run_path(run))))
            .collect(),
        other => other,
    }
}

fn run_path(run: &str) -> PathBuf {
    PathBuf::from(run)
}

/// The rows of a text that the terminal's width broke in one: the dialog's, /status's, a notice's
/// and those printed after the end. Ryuzi's folder name is a letter shorter, so it breaks
/// elsewhere.
pub fn joined(rows: Vec<String>) -> Vec<String> {
    let mut whole: Vec<String> = Vec::new();
    for row in rows {
        let text = row.trim_start();
        let indent = row.len() - text.len();
        let last = whole.last_mut().filter(|_| !text.is_empty());
        let between = last.as_ref().and_then(|last| match indent {
            0 => ["Worktree kept. ", "Couldn't remove ", "Returned to "]
                .iter()
                .any(|start| last.starts_with(start))
                .then_some(""),
            2 if last.starts_with("∷ ") => Some(" "),
            2 if last.starts_with("❯ <bash-stdout>") => Some(""),
            5 if REFUSED.iter().any(|words| last.contains(words)) => Some(" "),
            24 if last.ends_with("Stays at") => Some(" "),
            24 if last.contains("Stays at ") => Some(""),
            30 if last.starts_with("  cwd:") => Some(""),
            _ => None,
        });
        match last.zip(between) {
            Some((last, between)) => last.extend([between, text]),
            None => whole.push(row),
        }
    }
    whole
}

/// The rows without what differs by run or by the second it was read: the header, which other
/// tests compare, the time of a completed Turn, the effort notice and the footer's hints.
pub fn comparable(rows: Vec<String>) -> Vec<String> {
    let mut rows: Vec<String> = rows
        .into_iter()
        .map(|row| row.replace('\u{a0}', " ").trim_end().to_owned())
        .map(|row| {
            let command = row.split_once(" --resume ");
            if let Some((command, id)) = command.filter(|_| !row.starts_with('∷')) {
                assert!(id.starts_with("{session") || id.len() == 36, "{row}");
                return command.to_owned();
            }
            for words in REFUSED {
                if let Some(at) = row.find(words) {
                    return row[..at + words.len()].to_owned();
                }
            }
            if row.starts_with("  ⏸ manual mode on") {
                return "  ⏸ manual mode on".to_owned();
            }
            if row.trim_start() == "◐ medium · /effort" {
                return String::new();
            }
            match row.strip_prefix("✻ ").and_then(|row| row.split_once(" · ")) {
                Some((_, rest)) => match rest.split_once(" · ") {
                    Some((_, more)) => format!("✻ {more}"),
                    None => "✻".to_owned(),
                },
                None => row,
            }
        })
        .collect();
    let model = |row: &String| row.ends_with("· API Usage Billing");
    if let Some(model) = rows.iter().take(4).position(model) {
        rows.drain(..=model + 1);
    }
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

/// `rows` with the blocks of a `!` command as the rows it had when it was typed.
fn as_typed(rows: Vec<String>) -> Vec<String> {
    let mut typed: Vec<String> = Vec::new();
    for row in rows {
        let output = row.strip_prefix("❯ <bash-stdout>");
        let output = output.and_then(|row| row.split_once("</bash-stdout>"));
        if let Some((output, _)) = output {
            typed.pop();
            typed.push(format!("  ⎿  {output}"));
            continue;
        }
        let command = row.strip_prefix("❯ <bash-input>");
        match command.and_then(|row| row.strip_suffix("</bash-input>")) {
            Some(command) => typed.push(format!("! {command}")),
            None => typed.push(row),
        }
    }
    typed
}

/// A recorded step's typing.
pub fn input(label: &str, input: &Value) -> Vec<Step> {
    let parts = input.as_array().unwrap();
    if parts.len() == 2 && parts[0] == parts[1] {
        let key = parts[0]["keys"][0].as_str().unwrap();
        return vec![keys_apart(&format!("{label}-keys"), &[key, key], 300)];
    }
    let parts = parts.iter().enumerate();
    let step = |(n, part): (usize, &Value)| match part.get("text") {
        Some(typed) => text(&format!("{label}-text-{n}"), typed.as_str().unwrap()),
        None => {
            let key = part["keys"][0].as_str().unwrap();
            let key = if key == "Escape" { "Esc" } else { key };
            keys(&format!("{label}-key-{n}"), &[key])
        }
    };
    parts.map(step).collect()
}
