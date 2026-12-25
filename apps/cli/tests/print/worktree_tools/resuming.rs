//! A Session resumed after it was in a worktree (f12-background-and-delegated-work/81): the
//! replays of fixtures/background/worktree-resume-print.json, each case with its launches in
//! order in one disposable repository. A launch compares its exit status, stderr, working
//! directory and result, what the Provider is told in it, and what it leaves: git's worktrees
//! and branches, the folders, and whether the journal still names a worktree for the Session.

use super::*;
use std::path::PathBuf;
use std::process::Command;

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/background/worktree-resume-print.json"
    ))
    .unwrap()
}

/// The folders of one case's run, the Sessions its launches made, and where the next one starts.
struct Case {
    dirs: FreshDirs,
    sessions: Vec<String>,
    at: PathBuf,
}

impl Case {
    fn root(&self) -> PathBuf {
        self.dirs.harness().to_path_buf()
    }

    fn ws(&self) -> PathBuf {
        self.dirs.workspace.clone()
    }

    fn tree(&self, name: &str) -> PathBuf {
        folders_path(&self.dirs, name)
    }

    fn git(&self, dir: &Path, args: &[&str]) -> String {
        git(&self.dirs, dir, args)
    }

    /// A recorded text with this run's places and Sessions, as Ryuzi spells it.
    fn placed(&self, recorded: &str) -> String {
        let mut text = recorded.replace(r"{run}\ws", &self.ws().to_string_lossy());
        for (n, session) in self.sessions.iter().enumerate() {
            text = text.replace(&format!("{{session{}}}", n + 1), session);
        }
        ryuzi(&text.replace("{run}", &self.root().to_string_lossy()))
    }

    /// Ryuzi's text with the recording's names for this run's places, processes and Sessions.
    fn norm(&self, text: &str) -> String {
        let mut text = text.to_owned();
        let posix = |path: &Path| {
            let slash = forward(path);
            format!("/{}{}", slash[..1].to_ascii_lowercase(), &slash[2..])
        };
        let (ws, root) = (self.ws(), self.root());
        for (path, name) in [
            (ws.to_string_lossy().into_owned(), r"{run}\ws"),
            (forward(&ws), "{runSlash}/ws"),
            (posix(&ws), "{runPosix}/ws"),
            (self.dirs.workspace_in_bash_tmp(), "{runPosix}/ws"),
            (root.to_string_lossy().into_owned(), "{run}"),
            (forward(&root), "{runSlash}"),
            (posix(&root), "{runPosix}"),
            (
                self.dirs
                    .workspace_in_bash_tmp()
                    .trim_end_matches("/workspace")
                    .to_owned(),
                "{runPosix}",
            ),
        ] {
            text = text.replace(&path, name);
        }
        for (n, session) in self.sessions.iter().enumerate() {
            text = text.replace(session, &format!("{{session{}}}", n + 1));
        }
        let pid = regex::Regex::new(r"\(pid \d+\)").unwrap();
        pid.replace_all(&text, "(pid {pid})").into_owned()
    }

    fn journals(&self) -> Vec<PathBuf> {
        let projects = fs::read_dir(self.dirs.dir("config").join("projects"));
        (projects.into_iter().flatten())
            .flat_map(|project| fs::read_dir(project.unwrap().path()).unwrap())
            .map(|file| file.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
            .collect()
    }

    /// The folder the journal of `session` says the Session is in a worktree at, if it says so.
    fn bound(&self, session: &str) -> Option<String> {
        let name = format!("{session}.jsonl");
        let journals = self.journals();
        let journal = journals.iter().find(|path| path.ends_with(&name));
        let text = fs::read_to_string(journal.expect("the Session's journal")).unwrap();
        let rows = text
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap());
        let row = rows.filter(|row| row["type"] == "worktree-state").last()?;
        let path = row["worktreeSession"]["worktreePath"].as_str()?;
        Some(self.norm(path))
    }

    /// Another folder in the journal than the worktree the Session was in.
    fn change_journal(&self, path: &Path) {
        for journal in self.journals() {
            let text = fs::read_to_string(&journal).unwrap();
            let mut changed = String::new();
            for line in text.lines() {
                let mut row: Value = serde_json::from_str(line).unwrap();
                if row["worktreeSession"].is_object() {
                    row["worktreeSession"]["worktreePath"] = json!(path);
                    row.as_object_mut().unwrap().remove("crc");
                    let body = row.to_string();
                    let crc = crc32(body.as_bytes());
                    let body = &body[..body.len() - 1];
                    changed.push_str(&format!("{body},\"crc\":\"{crc:08x}\"}}\n"));
                } else {
                    changed.push_str(&format!("{line}\n"));
                }
            }
            fs::write(&journal, changed).unwrap();
        }
    }

    fn add_worktree(&self, path: &Path, branch: &str) {
        let path = path.to_string_lossy();
        let ws = self.ws();
        self.git(&ws, &["worktree", "add", "-q", "-b", branch, &path, "HEAD"]);
    }

    fn lock(&self, name: &str, pid: u32) {
        let reason = format!("ryuzi session {name} (pid {pid})");
        let path = self.tree(name).to_string_lossy().into_owned();
        let ws = self.ws();
        self.git(&ws, &["worktree", "lock", "--reason", &reason, &path]);
    }

    fn unlock(&self, name: &str) {
        let path = self.tree(name).to_string_lossy().into_owned();
        let ws = self.ws();
        self.git(&ws, &["worktree", "unlock", &path]);
    }

    /// git removes the worktree and its lock; the branch stays.
    fn remove(&self) {
        let path = self.tree("c12wt").to_string_lossy().into_owned();
        let ws = self.ws();
        self.git(&ws, &["worktree", "remove", "-f", "-f", &path]);
    }

    /// The worktree `name` moved out of the repository, and a junction to it in its place.
    fn move_away(&self, name: &str) {
        let away = self.root().join("away");
        fs::rename(self.tree(name), &away).unwrap();
        junction(&self.tree(name), &away);
    }

    /// The case's repository before its first launch.
    fn prepare(&self, name: &str) {
        repository(&self.dirs, &[]);
        let other = self.tree("other");
        match name {
            "print-path" | "print-w-exists" => self.add_worktree(&other, "worktree-other"),
            "print-w-exists-plain" => put(&self.tree("c12wt").join("note.txt"), "note"),
            "print-w-exists-link" => {
                self.add_worktree(&other, "worktree-other");
                self.move_away("other");
            }
            "print-w-exists-held" => {
                self.add_worktree(&other, "worktree-other");
                self.lock("other", std::process::id());
            }
            "print-w-exists-dead" => {
                self.add_worktree(&other, "worktree-other");
                self.lock("other", 999_999);
            }
            "print-changed-far" => self.add_worktree(&self.root().join("far"), "far"),
            _ => {}
        }
        // The other folders a launch of these cases starts in are trusted, as in the recording.
        let trusted = [
            self.ws(),
            self.root().join("elsewhere"),
            self.root().join("other-repo"),
        ];
        let projects: Map<String, Value> = (trusted.iter())
            .map(|path| (forward(path), json!({"hasTrustDialogAccepted": true})))
            .collect();
        let known = json!({ "projects": projects }).to_string();
        fs::write(state_file(&self.dirs), known).unwrap();
    }

    /// What the person, or another process, does before the second launch.
    fn change(&mut self, name: &str) {
        let tree = self.tree("c12wt");
        let note = |folder: &Path| put(&folder.join("note.txt"), "note\n");
        let away = self.root().join("away");
        match name {
            "print-gone" => self.remove(),
            "print-folder-gone" => fs::remove_dir_all(&tree).unwrap(),
            "print-plain" | "print-plain-text" | "print-plain-json" => {
                self.remove();
                note(&tree);
            }
            "print-link-out" => {
                self.remove();
                note(&away);
                junction(&tree, &away);
            }
            "print-link-moved" => self.move_away("c12wt"),
            "print-held" => {
                self.unlock("c12wt");
                self.lock("c12wt", std::process::id());
            }
            "print-elsewhere" => {
                self.at = self.root().join("elsewhere");
                note(&self.at);
            }
            "print-other-repo" => {
                self.at = self.root().join("other-repo");
                note(&self.at);
                self.git(&self.at, &["init", "-q", "-b", "main"]);
            }
            "print-changed-plain" => {
                note(&away);
                self.change_journal(&away);
            }
            "print-changed-far" => self.change_journal(&self.root().join("far")),
            "print-changed-main" => self.change_journal(&self.ws()),
            "print-changed-other" => {
                let other = self.root().join("other-repo");
                note(&other);
                self.git(&other, &["init", "-q", "-b", "main"]);
                self.change_journal(&other);
            }
            "print-unlocked" => self.unlock("c12wt"),
            "print-from-tree" => self.at = tree,
            _ => panic!("{name}: no change is known"),
        }
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

/// The recorded case's replies as the mock's queue.
fn queue(case: &Case, recorded: &Value) -> Vec<String> {
    let mut args = Vec::new();
    for (n, event) in recorded["queue"].as_array().unwrap().iter().enumerate() {
        let message = format!("msg_r_{n}");
        let script = match event.get("toolUse") {
            Some(call) => {
                let mut input = call["input"].clone();
                for value in input.as_object_mut().unwrap().values_mut() {
                    if let Some(text) = value.as_str() {
                        *value = json!(case.placed(text));
                    }
                }
                let text = |key: &str| call[key].as_str().unwrap();
                tool_use_script(&message, text("id"), text("name"), &input.to_string())
            }
            None => text_script(&message, event["text"].as_str().unwrap()),
        };
        let file = case.root().join(format!("queue-{n}.sse"));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    args
}

/// What a Provider is told: a tool result, or an environment update.
#[derive(Debug)]
enum Told {
    Result(String, String, bool),
    Update(String),
}

/// What the launch's last request says after the prompt that began it.
fn told(case: &Case, body: &Value, prompt: &str) -> Vec<Told> {
    let messages = body["messages"].as_array().unwrap();
    let texts = |message: &Value| -> Vec<Value> {
        match &message["content"] {
            Value::Array(blocks) => blocks.clone(),
            text => vec![json!({"type": "text", "text": text})],
        }
    };
    let begun = messages
        .iter()
        .rposition(|m| m["role"] == "user" && texts(m).iter().any(|b| b["text"] == prompt))
        .unwrap_or_else(|| panic!("no prompt {prompt:?} in {messages:#?}"));
    let mut told = Vec::new();
    for block in messages[begun..].iter().flat_map(texts) {
        if block["type"] == "tool_result" {
            let id = block["tool_use_id"].as_str().unwrap().to_owned();
            let failed = block["is_error"] == true;
            if id != "toolu_w_sel" {
                told.push(Told::Result(id, case.norm(&content(&block)), failed));
            }
        } else if let Some(text) = block["text"].as_str() {
            if text.starts_with("# Environment update") {
                told.push(Told::Update(case.norm(text)));
            }
        }
    }
    told
}

fn recorded_told(launch: &Value) -> Vec<Told> {
    let requests = launch["requests"].as_array().unwrap();
    let members = requests.iter().flat_map(|r| r.as_array().unwrap());
    members
        .filter_map(|member| {
            if let Some(update) = member["system"].as_str() {
                return Some(Told::Update(update.to_owned()));
            }
            let id = member["result"].as_str()?.to_owned();
            let text = member["content"].as_str().unwrap().to_owned();
            Some(Told::Result(id, text, member["is_error"] == true))
        })
        .collect()
}

/// Replays the recorded case `name` and compares every launch with it.
pub(super) fn replay(name: &str) {
    let recording = recording();
    let recorded = &recording["cases"][name];
    assert!(recorded.is_object(), "no case {name}");
    let dirs = FreshDirs::new();
    let mut case = Case {
        at: dirs.workspace.clone(),
        dirs,
        sessions: Vec::new(),
    };
    case.prepare(name);
    let args = queue(&case, recorded);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&case.root(), &args);
    let mut seen = 0;
    for (n, recorded) in recorded["launches"].as_array().unwrap().iter().enumerate() {
        let label = format!("{name}, launch {}", n + 1);
        if recorded.get("before").is_some() {
            case.change(name);
        }
        let argv: Vec<String> = (recorded["argv"].as_array().unwrap().iter())
            .map(|arg| case.placed(arg.as_str().unwrap()))
            .collect();
        let output = case
            .dirs
            .command(&argv)
            .current_dir(&case.at)
            .env(
                "ANTHROPIC_MODEL",
                recording["provider"]["targetModel"].as_str().unwrap(),
            )
            .env("RYUZI_CONFIG_DIR", case.dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("PATH", path_with_git())
            .envs(git_environment(&case.dirs))
            .stdin(Stdio::null())
            .output()
            .expect("launch the packaged binary");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        let records: Vec<Value> = stdout
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let init = records.iter().find(|r| r["subtype"] == "init");
        if let Some(session) = init.and_then(|init| init["session_id"].as_str()) {
            if !case.sessions.iter().any(|known| known == session) {
                case.sessions.push(session.to_owned());
            }
        }
        assert_eq!(
            output.status.code().map(i64::from),
            recorded["exitCode"].as_i64(),
            "{label}: {stderr}{stdout}"
        );
        assert_eq!(
            case.norm(&stderr),
            ryuzi(recorded["stderrUtf8"].as_str().unwrap()),
            "{label}: stderr"
        );
        let cwd = init.map(|init| case.norm(init["cwd"].as_str().unwrap()));
        let want = recorded["init"]["cwd"].as_str().map(ryuzi);
        assert_eq!(cwd, want, "{label}: the working directory");
        let result = records.iter().find(|r| r["type"] == "result");
        if let Some(want) = recorded["result"].as_object() {
            let got = result.unwrap_or_else(|| panic!("{label}: no result in {stdout}"));
            for (key, want) in want {
                let got = match &got[key] {
                    Value::Array(errors) => errors
                        .iter()
                        .map(|error| Value::from(case.norm(error.as_str().unwrap())))
                        .collect(),
                    Value::String(text) => case.norm(text).into(),
                    other => other.clone(),
                };
                assert_eq!(got, ryuzi_value(want), "{label}: {key}");
            }
        } else {
            assert_eq!(stdout, recorded["stdoutUtf8"].as_str().unwrap(), "{label}");
        }
        let log = mock.log();
        let bodies: Vec<Value> = (log[seen..].iter())
            .filter(|record| record["type"].str() == "request")
            .filter(|request| request["path"].str() == "/v1/messages")
            .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
            .collect();
        seen = log.len();
        let requests = recorded["requests"].as_array().unwrap();
        assert_eq!(bodies.len(), requests.len(), "{label}: requests");
        if let Some(body) = bodies.last() {
            let got = told(&case, body, &argv[1]);
            let want = recorded_told(recorded);
            assert_eq!(got.len(), want.len(), "{label}: {got:#?}\n{want:#?}");
            for (got, want) in got.iter().zip(&want) {
                match (got, want) {
                    (Told::Update(got), Told::Update(want)) => compare_text(&label, want, got),
                    (Told::Result(id, got, failed), Told::Result(want_id, want, want_failed)) => {
                        assert_eq!((id, failed), (want_id, want_failed), "{label}: {got}");
                        compare_text(&format!("{label} {id}"), want, got);
                    }
                    _ => panic!("{label}: {got:?} in place of {want:?}"),
                }
            }
        }
        left(&case, &label, &recorded["after"]);
    }
    assert_eq!(case.dirs.ssh_log(), "", "git tried ssh");
}

/// What the launch left on disk and in the journals.
fn left(case: &Case, label: &str, after: &Value) {
    let lines = |text: String| -> Vec<String> {
        text.lines()
            .filter(|line| !line.is_empty() && !line.starts_with("HEAD "))
            .map(|line| case.norm(line))
            .collect()
    };
    let recorded = |key: &str| -> Vec<String> {
        let recorded = after[key].as_array().unwrap().iter();
        recorded
            .map(|line| ryuzi(line.as_str().unwrap()))
            .filter(|line| !line.is_empty() && !line.starts_with("HEAD "))
            .collect()
    };
    let ws = case.ws();
    let listed = case.git(&ws, &["worktree", "list", "--porcelain"]);
    assert_eq!(lines(listed), recorded("worktreeList"), "{label}");
    let format = "%(refname:short) %(subject)";
    let branches = case.git(&ws, &["branch", "--format", format]);
    assert_eq!(lines(branches), recorded("branches"), "{label}: branches");
    let names = |folder: &Path| -> Vec<String> {
        let entries = fs::read_dir(folder).into_iter().flatten();
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let trees = ws.join(".ryuzi").join("worktrees");
    let folders: Map<String, Value> = (names(&trees).into_iter())
        .map(|name| (name.clone(), json!(names(&trees.join(name)))))
        .collect();
    assert_eq!(json!(folders), after["folders"], "{label}: folders");
    for (n, session) in case.sessions.iter().enumerate() {
        let rows = &after["worktreeState"][format!("{{session{}}}", n + 1)];
        let last = rows.as_array().and_then(|rows| rows.last());
        let path = last.and_then(|row| row["worktreePath"].as_str());
        assert_eq!(
            case.bound(session),
            path.map(ryuzi),
            "{label}: the worktree the journal names"
        );
    }
}
