//! Replays a case of the marketplace-source recordings: the bare repositories that stand for the
//! public hosts, the git file whose `insteadOf` rules lead there, the loopback web server, the
//! stand-in ssh, and what a case leaves, in the recordings' placeholders.

// Each test target that includes it uses a part of it.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Map, Value};

use crate::common::mock::{text_script, MockProvider};
use crate::common::plugin::ryuzi_names;
use crate::common::FreshDirs;

#[path = "zip.rs"]
pub mod zip;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The folders of a run that a text or a JSON file names in another way than by its path, as an
/// entry's command does: as recorded, and as they are here.
const NAMED_FOLDERS: [(&str, &str); 6] = [
    (r"%CD%\profile", r"%CD%\config"),
    (r"%CD%\\profile", r"%CD%\\config"),
    (r"%CD%\ws", r"%CD%\workspace"),
    (r"%CD%\\ws", r"%CD%\\workspace"),
    (r"{home}\WS", r"{home}\WORKSPACE"),
    (r"{home}\\WS", r"{home}\\WORKSPACE"),
];

/// How many cases of a test run at the same time.
const AT_ONCE: usize = 3;

/// The recording `name` of the extensions family.
pub fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/extensions")
        .join(name);
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("no {key} in {value}"))
}

/// The folder of git's commands. No folder a run looks for programs in has an ssh, so that the
/// question whether GitHub knows this user never leaves the machine.
fn git_folder() -> PathBuf {
    let path = env::var_os("PATH").expect("PATH");
    let folder = env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file() && !folder.join("ssh.exe").is_file());
    folder.expect("a folder of PATH with git.exe and without ssh.exe")
}

/// `PATH` for a run: git, and nothing with an ssh of its own.
pub fn search_path() -> std::ffi::OsString {
    let windows = PathBuf::from(env::var_os("SystemRoot").unwrap());
    let folders = [git_folder(), windows.join("system32"), windows];
    env::join_paths(folders).unwrap()
}

/// The comparator's words with Ryuzi's names, and without its built-in directory, which has no
/// counterpart (f10-extensions-and-hooks R69, withdrawn).
pub fn ryuzis(text: &str) -> String {
    ryuzi_names(text)
        .replace(
            "  > anthropic-plugin-directory\n    Source: Built in (Anthropic Directory)\n\n",
            "",
        )
        .replace("anthropic-plugin-directory, ", "")
        .replace(
            "Available marketplaces: anthropic-plugin-directory",
            "Available marketplaces: ",
        )
        .replace(
            "Anthropic Directory (built in) could not be refreshed and was skipped (see \
             --debug)\n",
            "",
        )
        .replace(".claude/", ".ryuzi/")
        .replace(".claude\\", ".ryuzi\\")
        .replace("CLAUDE_CODE_PLUGIN_", "RYUZI_PLUGIN_")
        .replace("CLAUDE_CODE_DISABLE_", "RYUZI_DISABLE_")
        .replace("CLAUDECODE", "RYUZI")
        .replace("Claude-Code-Plugin-Manager", "Ryuzi-Plugin-Manager")
        .replace("claude-plugin-session-", "ryuzi-plugin-session-")
        .replace("Claude Code", "Ryuzi")
        .replace("claude plugin ", "ryuzi plugin ")
}

/// The parts of two outcomes that differ.
pub fn differences(did: &Outcome, recorded: &Outcome) -> Vec<String> {
    let mut found = Vec::new();
    let mut compare = |what: String, did: String, recorded: String| {
        if did != recorded {
            // From a little before the first character that differs.
            let same = did
                .chars()
                .zip(recorded.chars())
                .take_while(|(a, b)| a == b);
            let from = same.count().saturating_sub(40);
            let part = |text: &str| text.chars().skip(from).take(300).collect::<String>();
            let (did, recorded) = (part(&did), part(&recorded));
            found.push(format!("  {what}\n     did {did}\n    want {recorded}"));
        }
    };
    let launches = did.launches.len().max(recorded.launches.len());
    for index in 0..launches {
        let shown = |outcome: &Outcome| format!("{:?}", outcome.launches.get(index));
        compare(format!("launch {index}"), shown(did), shown(recorded));
    }
    let names = did.files.keys().chain(recorded.files.keys());
    for name in names.collect::<std::collections::BTreeSet<_>>() {
        let shown = |outcome: &Outcome| format!("{:?}", outcome.files.get(name));
        compare(name.clone(), shown(did), shown(recorded));
    }
    let shown = |lines: &[String]| format!("{lines:?}");
    compare(
        "folders".into(),
        shown(&did.folders),
        shown(&recorded.folders),
    );
    compare(
        "links".into(),
        format!("{:?}", did.links),
        format!("{:?}", recorded.links),
    );
    compare("git".into(), shown(&did.git), shown(&recorded.git));
    compare("ssh".into(), shown(&did.ssh), shown(&recorded.ssh));
    let (asked, wanted) = (&did.requests, &recorded.requests);
    compare(
        "requests".into(),
        format!("{asked:?}"),
        format!("{wanted:?}"),
    );
    found
}

/// Replays the cases of the recording `file` that `chosen` takes, `count` of them. `deviate` changes
/// what the recording says to what Ryuzi does on purpose.
pub fn assert_cases(
    file: &str,
    count: usize,
    chosen: impl Fn(&str) -> bool,
    deviate: impl Fn(&str, &mut Outcome) + Sync,
) {
    let fixture = fixture(file);
    let cases = fixture["cases"].as_array().unwrap();
    let left: Vec<&Value> = cases
        .iter()
        .filter(|case| chosen(text(case, "name")))
        .collect();
    assert_eq!(left.len(), count, "cases");
    let (left, wrong) = (Mutex::new(left), Mutex::new(Vec::new()));
    thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| loop {
                let Some(case) = left.lock().unwrap().pop() else {
                    break;
                };
                let name = text(case, "name");
                let run = Run::new(&fixture, case);
                let did = run.left(run.launch_all());
                run.assert_nobody_waits();
                let mut recorded = run.recorded();
                deviate(name, &mut recorded);
                let differ = differences(&did, &recorded);
                if !differ.is_empty() {
                    wrong
                        .lock()
                        .unwrap()
                        .push(format!("{name}\n{}", differ.join("\n")));
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(
        wrong.is_empty(),
        "{} differ\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A run's folders and what they hold, one case each.
pub struct Run<'a> {
    pub dirs: FreshDirs,
    trees: &'a Value,
    case: &'a Value,
    web: Option<Web>,
    /// How many commits each bare repository was given.
    commits: Mutex<BTreeMap<String, u64>>,
}

/// What a case came to: the streams and exit status of each launch, the files and folders left,
/// and what git, the web server and the stand-in ssh were asked.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outcome {
    pub launches: Vec<(String, String, i64)>,
    pub files: BTreeMap<String, String>,
    pub folders: Vec<String>,
    /// The links left, with where they lead.
    pub links: BTreeMap<String, String>,
    pub git: Vec<String>,
    pub requests: Vec<Value>,
    pub ssh: Vec<String>,
}

impl<'a> Run<'a> {
    /// The run of `case` of `fixture`, seeded.
    pub fn new(fixture: &'a Value, case: &'a Value) -> Run<'a> {
        let run = Run {
            dirs: FreshDirs::new(),
            trees: &fixture["contributions"]["trees"],
            case,
            web: case.get("web").map(Web::start),
            commits: Mutex::default(),
        };
        let home = run.dirs.harness();
        let base = home.to_string_lossy().replace('\\', "/");
        let mut rules = String::from("[credential]\n\thelper =\n[init]\n\tdefaultBranch = main\n");
        // This one goes through a proxy that refuses it, to the host's own name.
        let proxied = case["name"] == "proxy-github";
        if let Some(web) = run.web.as_ref().filter(|_| proxied) {
            rules += &format!("[http]\n\tproxy = http://127.0.0.1:{}\n", web.port);
        }
        for (side, address) in [
            ("https", "https://github.com/"),
            ("ssh", "git@github.com:"),
            ("https", "https://git.example.test/"),
            ("ssh", "git@git.example.test:"),
            ("https", "https://person:s3cr3t-word@git.example.test/"),
        ] {
            if !proxied {
                rules +=
                    &format!("[url \"file:///{base}/remotes/{side}/\"]\n\tinsteadOf = {address}\n");
            }
        }
        fs::write(home.join(".gitconfig"), rules).unwrap();
        let key = run.dirs.workspace.to_string_lossy().replace('\\', "/");
        let trust = json!({"projects": {key: {"hasTrustDialogAccepted": true}}});
        fs::write(run.path("profile/.ryuzi.json"), trust.to_string()).unwrap();
        run.act(&case["seed"]);
        run
    }

    /// Where the recordings' `rel` is in this run.
    pub fn path(&self, rel: &str) -> PathBuf {
        let rel = match rel.starts_with("made/") {
            // A command made this folder, and its hash goes by the names in it.
            true => rel.to_owned(),
            false => ryuzi_names(rel).replace("ws/.claude/", "ws/.ryuzi/"),
        };
        match rel.split_once('/').unwrap_or((&rel, "")) {
            ("ws", rest) => self.dirs.workspace.join(rest),
            ("profile", rest) => self.dirs.dir("config").join(rest),
            _ => self.dirs.harness().join(&rel),
        }
    }

    /// Does what the driver did before a launch.
    fn act(&self, actions: &Value) {
        for action in actions.as_array().into_iter().flatten() {
            let (kind, value) = action.as_object().unwrap().iter().next().unwrap();
            let word = |index: usize| value[index].as_str().unwrap();
            match kind.as_str() {
                "commit" => self.commit(
                    word(0),
                    &self.trees[word(1)],
                    text(action, "branch"),
                    action["tag"].as_str(),
                ),
                "write" => {
                    let path = self.path(word(0));
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(&path, self.placed(word(1), word(0).ends_with(".json"))).unwrap();
                }
                "zip" => {
                    let path = self.path(word(0));
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(&path, zip::written(value[1].as_object().unwrap())).unwrap();
                }
                "move" => fs::rename(self.path(word(0)), self.path(word(1))).unwrap(),
                "remove" => remove_tree(&self.path(value.as_str().unwrap())),
                "junction" => {
                    // `mklink` takes a slash for the start of an option.
                    let place = |index| self.path(word(index)).display().to_string();
                    let made = Command::new("cmd")
                        .args(["/d", "/c", "mklink", "/J"])
                        .args([0, 1].map(|index| place(index).replace('/', "\\")))
                        .creation_flags(CREATE_NO_WINDOW)
                        .output()
                        .unwrap();
                    assert!(made.status.success(), "{made:?}");
                }
                "set" => {
                    let file = self.path(word(0));
                    let mut whole = fs::read(&file).map_or(json!({}), |bytes| {
                        serde_json::from_slice(&bytes).expect("a JSON file")
                    });
                    let mut at = &mut whole;
                    for key in value[1].as_array().unwrap() {
                        at = match key.as_u64() {
                            Some(index) => &mut at[index as usize],
                            None => &mut at[key.as_str().unwrap()],
                        };
                    }
                    *at = match value[2].as_str() {
                        Some(text) => json!(self.placed(text, false)),
                        None => value[2].clone(),
                    };
                    fs::create_dir_all(file.parent().unwrap()).unwrap();
                    fs::write(&file, serde_json::to_string_pretty(&whole).unwrap()).unwrap();
                }
                other => panic!("unknown action {other}"),
            }
        }
    }

    /// Adds a commit of `tree` to `branch` of the bare repository `rel`, made when it is not there.
    /// Two repositories that are given the same trees have the same commits, as the two sides of a
    /// host do.
    fn commit(&self, rel: &str, tree: &Value, branch: &str, tag: Option<&str>) {
        let when = {
            let mut commits = self.commits.lock().unwrap();
            let given = commits.entry(rel.to_owned()).or_default();
            *given += 1;
            1_767_225_600 + *given
        };
        let repository = self.path(rel);
        let git = |args: &[&str], input: &str| {
            let mut git = Command::new(git_folder().join("git.exe"));
            git.args(args)
                .env("HOME", self.dirs.harness())
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "NUL")
                .env_remove("GIT_DIR")
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let mut git = git.spawn().unwrap();
            git.stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
            let output = git.wait_with_output().unwrap();
            assert!(output.status.success(), "git {args:?}: {output:?}");
        };
        let folder = repository.to_string_lossy();
        if !repository.join("objects").is_dir() {
            // A recording names the text files of a repository in a seeded folder, but not its
            // objects.
            if repository.is_dir() {
                remove_tree(&repository);
            }
            fs::create_dir_all(repository.parent().unwrap()).unwrap();
            git(
                &[
                    "init",
                    "--quiet",
                    "--bare",
                    "--initial-branch=main",
                    &folder,
                ],
                "",
            );
        }
        let there = |branch: &str| repository.join("refs/heads").join(branch).is_file();
        let mut stream = format!(
            "commit refs/heads/{branch}\ncommitter Probe <probe@example.invalid> {when} +0000\n\
             data 2\nx\n"
        );
        if !there(branch) && there("main") {
            stream += "from refs/heads/main\n";
        } else if there(branch) {
            stream += &format!("from refs/heads/{branch}^0\n");
        }
        stream += "deleteall\n";
        for (name, content) in tree.as_object().unwrap() {
            let content = content.as_str().unwrap();
            stream += &format!(
                "M 100644 inline {}\ndata {}\n{content}\n",
                ryuzi_names(name),
                content.len()
            );
        }
        if let Some(tag) = tag {
            stream += &format!("reset refs/tags/{tag}\nfrom refs/heads/{branch}\n\n");
        }
        let into = format!("--git-dir={folder}");
        git(&[&into, "fast-import", "--quiet", "--force"], &stream);
    }

    pub fn port(&self) -> u16 {
        self.web.as_ref().map_or(0, |web| web.port)
    }

    /// A recorded text with this run's paths, escaped as in a JSON file when `escaped`.
    fn placed(&self, text: &str, escaped: bool) -> String {
        let mut text = ryuzis(text).replace("{port}", &self.port().to_string());
        for (recorded, here) in NAMED_FOLDERS {
            text = text.replace(recorded, here);
        }
        for (name, path) in self.places() {
            let path = path.to_string_lossy().into_owned();
            let forward = path.replace('\\', "/");
            text = text.replace(&format!("{name}/"), &format!("{forward}/"));
            text = match escaped {
                true => text.replace(name, &path.replace('\\', "\\\\")),
                false => text.replace(name, &path),
            };
        }
        text
    }

    fn places(&self) -> [(&'static str, PathBuf); 3] {
        [
            ("{ws}", self.dirs.workspace.clone()),
            ("{profileDir}", self.dirs.dir("config").to_path_buf()),
            ("{home}", self.dirs.harness().to_path_buf()),
        ]
    }

    /// What a run wrote or said with its paths, times and other changing parts as the recordings'
    /// placeholders.
    pub fn shown(&self, text: &str) -> String {
        static CHANGING: LazyLock<[(Regex, &str); 10]> = LazyLock::new(|| {
            [
                (
                    r"(plugin-session-)[0-9a-f]{16}(\\+[\w@-]+-)[0-9a-f]{8}\b",
                    "$1{random}$2{random}",
                ),
                (r#"("contentHash": ")[0-9a-f]{64}"#, "$1{sha256}"),
                (r"\b(mcpb|bundles)(\\+)[0-9a-f]{20}\b", "$1$2{contentHash}"),
                (
                    r#"("sourceIdentity": ")[0-9.:]+"#,
                    "$1{inode}:{size}:{mtimeMs}:{ctimeMs}",
                ),
                (r"\.\.~[bcdfghjkmpqvwxyz]{6}", "..~{random}"),
                (r"temp_git_\d+_[a-z0-9]+", "temp_git_{random}"),
                (r"\btemp_\d+", "temp_{millis}"),
                (r#"("gitCommitSha": ")[0-9a-f]{40}""#, "$1{commit}\""),
                (r"after \d+ ms", "after {n} ms"),
                // curl 8.21 writes the address as `host:port`.
                (
                    r"(Failed to connect to [\d.]+):(\d+) after",
                    "$1 port $2 after",
                ),
            ]
            .map(|(pattern, name)| (Regex::new(pattern).unwrap(), name))
        });
        static TIME: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z").unwrap());
        let mut text = text.replace("~\\config\\", "~\\profile\\");
        let temp = ("{home}\\temp", self.dirs.dir("temp").to_path_buf());
        for (name, path) in [temp].into_iter().chain(self.places()) {
            let path = path.to_string_lossy().into_owned();
            for (spelling, name) in [
                (path.replace('\\', "\\\\"), name.replace('\\', "\\\\")),
                (path.clone(), name.to_owned()),
                (path.replace('\\', "/"), name.to_owned()),
            ] {
                text = text.replace(&spelling, &name);
            }
        }
        for (recorded, here) in NAMED_FOLDERS {
            text = text.replace(here, recorded);
        }
        if let Some(web) = &self.web {
            text = text.replace(&format!("127.0.0.1:{}", web.port), "127.0.0.1:{port}");
        }
        for (pattern, name) in CHANGING.iter() {
            text = pattern.replace_all(&text, *name).into_owned();
        }
        if has_changing_versions(self.case) {
            text = VERSION_START.replace_all(&text, "{start}").into_owned();
        }
        TIME.replace_all(&text, |time: &regex::Captures| {
            match time[0].starts_with("2026-01-01") {
                true => time[0].to_owned(),
                false => "{isoTime}".to_owned(),
            }
        })
        .into_owned()
    }

    /// The packaged binary with `argv`, in the recorded runs' environment.
    pub fn command(&self, argv: &[String]) -> Command {
        let case = self.case;
        let harness = self.dirs.harness();
        let forward = |path: PathBuf| path.to_string_lossy().replace('\\', "/");
        let mut command = self.dirs.command(argv);
        command
            .env_remove("XDG_CONFIG_HOME")
            .env("HOME", harness)
            .env("USERPROFILE", harness)
            .env("RYUZI_CONFIG_DIR", self.dirs.dir("config"))
            .env("DISABLE_AUTOUPDATER", "1")
            .env("RYUZI_DISABLE_NONESSENTIAL_TRAFFIC", "1")
            .env("HTTP_PROXY", "http://127.0.0.1:9")
            .env("HTTPS_PROXY", "http://127.0.0.1:9")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .envs(self.dirs.git_guard())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TRACE", forward(harness.join("git-trace.log")))
            .env("PATH", search_path())
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (name, value) in case["env"].as_object().into_iter().flatten() {
            let value = value.as_str().unwrap();
            let value = match value {
                "2000" => "10000".to_owned(),
                value => self.placed(value, false),
            };
            command.env(ryuzis(name), value);
        }
        if let Some(protocol) = case["allow"].as_str() {
            command.env("GIT_ALLOW_PROTOCOL", format!("file:{protocol}"));
        }
        if let Some(ssh) = case.get("ssh") {
            let folder = stand_in();
            let mut path = folder.as_os_str().to_owned();
            path.push(";");
            path.push(search_path());
            command
                .env("PATH", path)
                .env("SSH_STUB_LOG", harness.join("ssh-asked.log"))
                .env("SSH_STUB_SAYS", text(ssh, "says"))
                .env("SSH_STUB_EXIT", ssh["exit"].to_string())
                .env("SSH_STUB_WAIT", ssh["waitMs"].to_string());
            if case["allow"] == "ssh" {
                let program = format!("'{}'", forward(folder.join("ssh.exe")));
                command.env("GIT_SSH_COMMAND", program);
            }
        }
        command
    }

    /// The case's launches, one after the other.
    pub fn launch_all(&self) -> Vec<(String, String, i64)> {
        let launches = self.case["launches"].as_array().unwrap();
        launches
            .iter()
            .map(|launch| {
                self.act(&launch["before"]);
                let argv = self.words(launch);
                if launch.get("loaded").is_some() {
                    return self.loaded(&argv);
                }
                match argv[0] == "-p" {
                    true => self.print(&argv, text(launch, "stdoutUtf8").trim_end()),
                    false => self.said(self.command(&argv).output().unwrap()),
                }
            })
            .collect()
    }

    /// A print run whose recording has the plugins its init line lists.
    fn loaded(&self, argv: &[String]) -> (String, String, i64) {
        let (stdout, stderr, status) = self.print_until(argv, "ok", |_| {});
        let init = stdout
            .lines()
            .find(|line| line.contains("\"subtype\":\"init\""));
        let init: Value = serde_json::from_str(init.unwrap_or("null")).unwrap();
        (init["plugins"].to_string(), stderr, status)
    }

    fn words(&self, launch: &Value) -> Vec<String> {
        let words = launch["argv"].as_array().unwrap().iter();
        words
            .map(|word| self.placed(word.as_str().unwrap(), false))
            .collect()
    }

    /// The arguments of the case's launch `index`.
    pub fn argv(&self, index: usize) -> Vec<String> {
        self.words(&self.case["launches"][index])
    }

    /// The recorded print run: a `-long` one goes on until its automatic update is through.
    fn print(&self, argv: &[String], reply: &str) -> (String, String, i64) {
        self.print_until(argv, reply, |_| {
            let forced = self.case["env"].get("FORCE_AUTOUPDATE_PLUGINS").is_some();
            let old = self.path("profile/plugins/cache/c10-market/c10-plugin/1.0.0/.orphaned_at");
            let records = self.path("profile/plugins/installed_plugins.json");
            // The last thing the pass writes is the mark on the old copy, or the records when one
            // of them still names that. Without the variable nothing tells that it did not begin;
            // the forced one is through in less than this.
            let through = || {
                let records = fs::read_to_string(&records).unwrap_or_default();
                let has = |version: &str| records.contains(&format!("\"version\": \"{version}\""));
                old.is_file() || has("1.1.0") && has("1.0.0")
            };
            let end = Instant::now() + Duration::from_secs(if forced { 30 } else { 4 });
            while !through() && Instant::now() < end {
                thread::sleep(Duration::from_millis(20));
            }
        })
    }

    /// A print run against the mock Provider, which replies `reply`. In a `-long` case the
    /// automatic update begins at once and the reply is held until `released` returns; in the
    /// others it waits as long as it ever does.
    pub fn print_until(
        &self,
        argv: &[String],
        reply: &str,
        released: impl Fn(&mut Child),
    ) -> (String, String, i64) {
        let harness = self.dirs.harness();
        let queue = harness.join("reply.jsonl");
        fs::write(&queue, text_script("msg_done", reply)).unwrap();
        let long = text(self.case, "name").ends_with("-long");
        let mut args = vec!["--queue-events", queue.to_str().unwrap()];
        args.extend(long.then_some("--manual-ticks"));
        let mock = MockProvider::start_with(harness, &args);
        let mut command = self.command(argv);
        command
            .env("ANTHROPIC_API_KEY", "sk-ant-dummy")
            .env("ANTHROPIC_MODEL", "claude-sonnet-4-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env(
                "RYUZI_TEST_PLUGIN_UPDATE_DELAY_MS",
                if long { "0" } else { "600000" },
            );
        let mut child = command.spawn().unwrap();
        if long {
            released(&mut child);
            mock.tick(100);
        }
        let said = self.said(child.wait_with_output().unwrap());
        mock.finish();
        said
    }

    pub fn said(&self, output: Output) -> (String, String, i64) {
        let status = output.status.code().expect("an exit status");
        (
            self.shown(&String::from_utf8(output.stdout).unwrap()),
            self.shown(&String::from_utf8(output.stderr).unwrap()),
            status.into(),
        )
    }

    /// What the run left. Nothing of git may be at work any more.
    pub fn left(&self, launches: Vec<(String, String, i64)>) -> Outcome {
        let mut outcome = Outcome {
            launches,
            ..Outcome::default()
        };
        for (top, folder) in [
            ("ws", self.dirs.workspace.clone()),
            ("profile", self.dirs.dir("config").to_path_buf()),
            (".config", self.dirs.harness().join(".config")),
            ("elsewhere", self.dirs.harness().join("elsewhere")),
            ("bundles", self.dirs.harness().join("bundles")),
            ("seed", self.dirs.harness().join("seed")),
            ("first", self.dirs.harness().join("first")),
            ("made", self.dirs.harness().join("made")),
            ("bare", self.dirs.harness().join("bare")),
            ("commands", self.dirs.harness().join("commands")),
            ("secret", self.dirs.harness().join("secret")),
            ("main", self.dirs.harness().join("main")),
            ("beside", self.dirs.harness().join("beside")),
            (".git", self.dirs.harness().join(".git")),
        ] {
            self.walk(&folder, top, &mut outcome);
        }
        outcome.folders.sort();
        static GIT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"trace: built-in: git ((?:clone|ls-remote|sparse-checkout|read-tree) .*)")
                .unwrap()
        });
        let read =
            |name: &str| fs::read_to_string(self.dirs.harness().join(name)).unwrap_or_default();
        let trace = read("git-trace.log");
        let traced = trace.lines().filter_map(|line| GIT.captures(line));
        outcome.git = traced.map(|line| self.shown(&line[1])).collect();
        outcome.ssh = read("ssh-asked.log").lines().map(str::to_owned).collect();
        if let Some(web) = &self.web {
            outcome.requests = web.asked.lock().unwrap().clone();
        }
        let mut launches = self.case["launches"].as_array().unwrap().iter();
        if launches.any(|launch| launch["argv"][0] == "-p") {
            // The recording leaves out the files of the print runs' Sessions.
            let kept = |file: &str| {
                let session = file.starts_with("profile/") && !file.starts_with("profile/plugins/");
                !session || file == "profile/settings.json"
            };
            outcome.files.retain(|file, _| kept(file));
        }
        outcome
    }

    fn walk(&self, folder: &Path, rel: &str, outcome: &mut Outcome) {
        let of_plugins = ["profile/plugins", "elsewhere", "ws/elsewhere"]
            .iter()
            .filter_map(|folder| rel.strip_prefix(folder))
            .any(|below| {
                let market = below.strip_prefix("/marketplaces");
                below.is_empty() || market.is_some_and(|rest| rest.matches('/').count() < 2)
            });
        if of_plugins && folder.is_dir() {
            outcome.folders.push(rel.to_owned());
        }
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = format!("{rel}/{name}");
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                let target = fs::read_link(entry.path()).unwrap();
                let target = target.to_string_lossy();
                let target = target.strip_prefix(r"\\?\").unwrap_or(&target);
                let target = self.shown(target);
                outcome.links.insert(named(&rel), target);
            } else if kind.is_dir() {
                match name.as_str() {
                    ".git" => outcome.folders.push(rel),
                    _ => self.walk(&entry.path(), &rel, outcome),
                }
            } else if rel != "profile/.ryuzi.json" {
                let rel = match has_changing_versions(self.case) {
                    true => VERSION_START
                        .replace_all(&named(&rel), "{start}")
                        .into_owned(),
                    false => named(&rel),
                };
                let bytes = fs::read(entry.path()).unwrap();
                if bytes.starts_with(b"PK\x03\x04") {
                    for (inner, text) in zip::entries(&bytes) {
                        let inner = named(&format!("{rel}!/{inner}"));
                        outcome.files.insert(inner, self.shown(&text));
                    }
                    continue;
                }
                let text = match name.as_str() {
                    ".orphaned_at" => "{millis}".to_owned(),
                    _ => self.shown(&String::from_utf8_lossy(&bytes)),
                };
                outcome.files.insert(rel, text);
            }
        }
    }

    /// What the recording says of the case, in Ryuzi's names.
    pub fn recorded(&self) -> Outcome {
        let expect = &self.case["expect"];
        // The recorded limit of two seconds is ten here: on a busy machine git takes longer than
        // two to reach its server.
        let changing = |text: &str| {
            let text = text.replace("(timeout: 2s)", "(timeout: 10s)");
            self.shown(&ryuzis(
                &text.replace("timed out after 2s.", "timed out after 10s."),
            ))
        };
        let lines = |key: &str| -> Vec<String> {
            let lines = expect[key].as_array().into_iter().flatten();
            lines.map(|line| changing(line.as_str().unwrap())).collect()
        };
        let launches = self.case["launches"].as_array().unwrap();
        let files = expect["files"].as_object().unwrap();
        Outcome {
            launches: launches
                .iter()
                .map(|launch| {
                    let stdout = match launch.get("loaded") {
                        Some(loaded) => loaded.to_string(),
                        None => text(launch, "stdoutUtf8").to_owned(),
                    };
                    (
                        changing(&stdout),
                        changing(text(launch, "stderrUtf8")),
                        launch["exitCode"].as_i64().unwrap(),
                    )
                })
                .collect(),
            files: files
                .iter()
                .map(|(name, content)| {
                    let mut name = ryuzi_names(name).replace("ws/.claude/", "ws/.ryuzi/");
                    if has_changing_versions(self.case) {
                        name = VERSION_START.replace_all(&name, "{start}").into_owned();
                    }
                    (name, changing(content.as_str().unwrap()))
                })
                .collect(),
            links: expect["links"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(name, target)| (ryuzi_names(name), changing(target.as_str().unwrap())))
                .collect(),
            folders: lines("folders"),
            git: lines("git"),
            requests: expect["requests"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|request| {
                    let mut request = request.clone();
                    if let Some(agent) = request["userAgent"].as_str() {
                        request["userAgent"] = agent_name(&ryuzis(agent));
                    }
                    request
                })
                .collect(),
            ssh: lines("ssh"),
        }
    }

    /// Whether every request the web server is silent on was given up within a moment: a program
    /// that still waited for its answer would hold its connection.
    pub fn assert_nobody_waits(&self) {
        let Some(web) = &self.web else { return };
        let end = Instant::now() + Duration::from_secs(5);
        while web.waiting.load(Ordering::SeqCst) > 0 {
            assert!(Instant::now() < end, "something still waits for an answer");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits until the web server is silent on a request of `child`.
    pub fn until_asked(&self, child: &mut Child) {
        let web = self.web.as_ref().expect("a web server");
        let end = Instant::now() + Duration::from_secs(30);
        while web.waiting.load(Ordering::SeqCst) == 0 {
            assert!(child.try_wait().unwrap().is_none(), "it ended first");
            assert!(Instant::now() < end, "it never asked");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

static VERSION_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[0-9a-f]{12}\b|\{commitStart\}").unwrap());

/// Whether a version in `case` is the start of a commit id, or of the hash of files that name the
/// run's folder.
fn has_changing_versions(case: &Value) -> bool {
    let name = text(case, "name");
    name.starts_with("version-git") || name == "command-holds-cache"
}

/// The name of a file a run left, as the recordings have it.
fn named(rel: &str) -> String {
    static HASHES: LazyLock<[(Regex, &str); 2]> = LazyLock::new(|| {
        [
            (r"\b(mcpb|bundles)/[0-9a-f]{20}/", "$1/{contentHash}/"),
            (
                r"[0-9a-f]{16}\.metadata\.json$",
                "{sourceHash}.metadata.json",
            ),
        ]
        .map(|(pattern, name)| (Regex::new(pattern).unwrap(), name))
    });
    let mut rel = ryuzi_names(rel);
    for (pattern, name) in HASHES.iter() {
        rel = pattern.replace_all(&rel, *name).into_owned();
    }
    rel
}

/// Deletes a folder with git's read-only files in it.
fn remove_tree(path: &Path) {
    fn writable(path: &Path) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                writable(&entry.path());
            } else {
                let mut permissions = entry.metadata().unwrap().permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                permissions.set_readonly(false);
                fs::set_permissions(entry.path(), permissions).unwrap();
            }
        }
    }
    if path.is_dir() {
        writable(path);
        fs::remove_dir_all(path).unwrap();
    } else {
        fs::remove_file(path).unwrap();
    }
}

/// A program's name for itself; git's is of the version of this machine.
fn agent_name(agent: &str) -> Value {
    match agent.starts_with("git/") {
        true => "git/{version}".into(),
        false => agent.into(),
    }
}

/// The loopback server of a case: its answers by path, in order, the last one again and again.
struct Web {
    port: u16,
    asked: Arc<Mutex<Vec<Value>>>,
    /// How many requests it is silent on now.
    waiting: Arc<AtomicUsize>,
}

impl Web {
    fn start(answers: &Value) -> Web {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let web = Web {
            port: listener.local_addr().unwrap().port(),
            asked: Arc::default(),
            waiting: Arc::default(),
        };
        let answers = Arc::new(Mutex::new(answers.as_object().unwrap().clone()));
        let (asked, waiting) = (Arc::clone(&web.asked), Arc::clone(&web.waiting));
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let (answers, asked) = (Arc::clone(&answers), Arc::clone(&asked));
                let waiting = Arc::clone(&waiting);
                thread::spawn(move || answer(stream, &answers, &asked, &waiting));
            }
        });
        web
    }
}

fn answer(
    stream: TcpStream,
    answers: &Mutex<Map<String, Value>>,
    asked: &Mutex<Vec<Value>>,
    waiting: &AtomicUsize,
) {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    if reader.read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let mut words = first.split(' ');
    let (method, path) = (words.next().unwrap(), words.next().unwrap());
    let mut stream = reader.into_inner();
    if method == "CONNECT" {
        let entry = json!({"method": method, "path": path});
        asked.lock().unwrap().push(entry);
        let _ = stream
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let sign_in = headers
        .get("authorization")
        .map(|value| value.split(' ').next());
    let entry = json!({
        "method": method,
        "path": path,
        "userAgent": headers.get("user-agent").map(|agent| agent_name(agent)),
        "accept": headers.get("accept"),
        "authorization": sign_in,
    });
    asked.lock().unwrap().push(entry);
    let plain = path.split('?').next().unwrap();
    let next = {
        let mut answers = answers.lock().unwrap();
        let key = match answers.contains_key(plain) {
            true => plain,
            false => "*",
        };
        match answers.get_mut(key).and_then(Value::as_array_mut) {
            Some(left) if left.len() > 1 => left.remove(0),
            Some(left) => left[0].clone(),
            None => json!([404, {}, "not found"]),
        }
    };
    if next == "silent" {
        waiting.fetch_add(1, Ordering::SeqCst);
        // Until the other side goes.
        let _ = stream.read(&mut [0]);
        waiting.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    let body = next[2].as_str().unwrap();
    let mut head = format!(
        "HTTP/1.1 {} x\r\nContent-Length: {}\r\nConnection: close\r\n",
        next[0],
        body.len()
    );
    for (name, value) in next[1].as_object().unwrap() {
        head += &format!("{name}: {}\r\n", value.as_str().unwrap());
    }
    let _ = stream.write_all(format!("{head}\r\n{body}").as_bytes());
}

/// The folder of a stand-in `ssh.exe`, which says what the case's variables hold and opens no
/// connection. It is compiled once with the compiler that comes with Windows.
fn stand_in() -> &'static Path {
    static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("ssh-stand-in-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("ssh.cs"),
            r#"using System; using System.IO; using System.Threading;
static class Ssh {
  static int Main(string[] args) {
    Func<string, string> var = Environment.GetEnvironmentVariable;
    File.AppendAllText(var("SSH_STUB_LOG"), string.Join(" ", args) + "\n");
    Thread.Sleep(int.Parse(var("SSH_STUB_WAIT")));
    Console.Error.Write(var("SSH_STUB_SAYS") + "\n");
    return int.Parse(var("SSH_STUB_EXIT"));
  }
}
"#,
        )
        .unwrap();
        let windows = PathBuf::from(env::var_os("SystemRoot").unwrap());
        let output = Command::new(windows.join(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe"))
            .args(["/nologo", "/out:ssh.exe", "ssh.cs"])
            .current_dir(&folder)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        folder
    });
    &FOLDER
}
