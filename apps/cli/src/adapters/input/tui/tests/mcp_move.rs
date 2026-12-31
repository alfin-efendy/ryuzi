//! A slow MCP call that the shell moves to the background (F12 R36), replayed against the
//! comparator's recordings fixtures/background/bg-mcp-task-tty-120x40.json and
//! mcp-move-servers-120x40.json: a real server, over stdio the test binary itself and over HTTP
//! this process, answers the call when the test lets it, so that the client, the Actions and the
//! screen run together.

use super::*;
use crate::application::tools::mcp::Tasks;
use crate::application::tools::mcp_task::ShellMcp;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

/// The answer of the recordings' peer, in `dir`, to `message`, none to a notification: `quick`
/// answers `quick done: <text>` at once, `slow` and `hold` alike once the file `release-<text>`
/// is there.
fn answer(message: &Value, dir: &Path) -> Option<Value> {
    let result = match message["method"].as_str().unwrap() {
        "server/discover" => {
            let error = json!({"code":-32601,"message":"Method not found"});
            return Some(json!({"jsonrpc":"2.0","id":message["id"],"error":error}));
        }
        "initialize" => json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},
            "serverInfo":{"name":"peer-server","version":"0.1.0"}}),
        "tools/list" => {
            let tool = |name| json!({"name":name,"inputSchema":{"type":"object"}});
            json!({ "tools": TOOLS.map(tool) })
        }
        "tools/call" => {
            let params = &message["params"];
            let name = params["name"].as_str().unwrap();
            let text = params["arguments"]["text"].as_str().unwrap();
            while name != "quick" && !dir.join(format!("release-{text}")).exists() {
                thread::sleep(Duration::from_millis(20));
            }
            json!({"content":[{"type":"text","text":format!("{name} done: {text}")}]})
        }
        _ => return None,
    };
    Some(json!({"jsonrpc":"2.0","id":message["id"],"result":result}))
}

const TOOLS: [&str; 3] = ["slow", "quick", "hold"];

/// The recordings' peer over stdio (f12_62_peer.py, f12_82_peer.py) as the test binary, giving
/// each [`answer`] on its own; in mode `tasks` a 2026-07-28 server that makes the call a Task,
/// polled every second. Every line it receives goes to `peer.jsonl` in its workspace.
#[test]
fn moving_peer() {
    let Ok(mode) = std::env::var("RYUZI_TEST_MOVING_PEER") else {
        return;
    };
    let mut log = fs::File::create("peer.jsonl").unwrap();
    let mut tasks = Vec::new();
    let reply = |id: &Value, result: Value| json!({"jsonrpc":"2.0","id":id,"result":result});
    let done = |text: &str| json!([{"type":"text","text":format!("slow done: {text}")}]);
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        writeln!(log, "{line}").unwrap();
        let message: Value = serde_json::from_str(&line).unwrap();
        let (id, params) = (message["id"].clone(), &message["params"]);
        let capabilities = &params["_meta"]["io.modelcontextprotocol/clientCapabilities"];
        let declared = capabilities["extensions"]["io.modelcontextprotocol/tasks"].is_object();
        let out = match message["method"].as_str().unwrap() {
            "server/discover" if mode == "tasks" => reply(
                &id,
                json!({"resultType":"complete","supportedVersions":["2026-07-28"],
                "capabilities":{"tools":{},"extensions":{"io.modelcontextprotocol/tasks":{}}},
                "_meta":{"io.modelcontextprotocol/serverInfo":{"name":"peer-server",
                "version":"0.1.0"}}}),
            ),
            "tools/call" if mode == "tasks" && declared => {
                tasks.push(params["arguments"]["text"].as_str().unwrap().to_owned());
                let task = format!("peer-task-{}", tasks.len());
                reply(
                    &id,
                    json!({"resultType":"task","taskId":task,"status":"working",
                    "pollIntervalMs":1000}),
                )
            }
            "tasks/get" => {
                let task = params["taskId"].as_str().unwrap();
                let number: usize = task.rsplit('-').next().unwrap().parse().unwrap();
                let text = &tasks[number - 1];
                let state = match Path::new(&format!("release-{text}")).exists() {
                    true => json!({"resultType":"complete","taskId":task,"status":"completed",
                        "result":{"content":done(text)}}),
                    false => json!({"resultType":"complete","taskId":task,"status":"working"}),
                };
                reply(&id, state)
            }
            "tasks/cancel" => reply(&id, json!({"resultType":"complete"})),
            _ => {
                thread::spawn(move || {
                    if let Some(answer) = answer(&message, Path::new("")) {
                        println!("{answer}");
                    }
                });
                continue;
            }
        };
        println!("{out}");
    }
}

/// The recordings' peer over HTTP, giving each [`answer`] as a JSON body on the connection that
/// asked, and logging as over stdio: its URL.
pub(super) fn listening_peer(dir: &Path) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let dir = dir.to_owned();
    thread::spawn(move || {
        for connection in listener.incoming() {
            let (connection, dir) = (connection.unwrap(), dir.clone());
            thread::spawn(move || serve(connection, &dir));
        }
    });
    url
}

fn serve(mut connection: TcpStream, dir: &Path) {
    let mut input = BufReader::new(connection.try_clone().unwrap());
    loop {
        let (mut post, mut length) = (false, 0);
        loop {
            let mut line = String::new();
            if input.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim().to_ascii_lowercase();
            post |= line.starts_with("post ");
            if let Some(value) = line.strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
            if line.is_empty() {
                break;
            }
        }
        let mut body = vec![0; length];
        input.read_exact(&mut body).unwrap();
        let (status, body) = if post {
            let message: Value = serde_json::from_slice(&body).unwrap();
            let mut log = fs::OpenOptions::new();
            log.create(true).append(true);
            let mut log = log.open(dir.join("peer.jsonl")).unwrap();
            log.write_all(format!("{message}\n").as_bytes()).unwrap();
            match answer(&message, dir) {
                Some(answer) => ("200 OK", answer.to_string()),
                None => ("202 Accepted", String::new()),
            }
        } else {
            ("405 Method Not Allowed", String::new())
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        // The client may have given the answer up.
        let _ = connection.write_all((head + &body).as_bytes());
    }
}

/// The recorded case `name`, of either recording.
fn case(name: &str) -> Value {
    let recordings = [
        include_str!("../../../../../../../tests/fixtures/background/bg-mcp-task-tty-120x40.json"),
        include_str!("../../../../../../../tests/fixtures/background/mcp-move-servers-120x40.json"),
    ];
    let found = recordings.iter().find_map(|recording| {
        let recording: Value = serde_json::from_str(recording).unwrap();
        let mut cases = recording["cases"].as_array().unwrap().iter();
        cases.find(|c| c["name"] == name).cloned()
    });
    found.unwrap()
}

/// The rows of the recorded screen `label` of `case`, by their number.
fn recorded(case: &Value, label: &str) -> Vec<(usize, String)> {
    let screens = case["expect"]["screens"].as_array().unwrap();
    let at = screens.iter().position(|s| s["label"] == label).unwrap();
    // A snapshot equal to the one before it is written "as before".
    let rows = screens[..=at]
        .iter()
        .rev()
        .find_map(|s| s["rows"].as_array());
    let rows = rows.unwrap().iter();
    rows.map(|row| {
        let at = row[0].as_u64().unwrap() as usize;
        (at, row[1].as_str().unwrap().to_owned())
    })
    .collect()
}

/// The shell's screen with `count` turns of a Provider and the server `peer` in `mode`, over
/// stdio but in mode `http`, the shell moving after 100 ms.
pub(super) struct Moving<'a> {
    pub(super) shell: Shell<'a>,
    pub(super) record: ToolRecord,
    pub(super) dir: Scratch,
    _shutdown: mcp::Shutdown,
}

pub(super) fn moving<'a>(
    boot: &'a mut Boot,
    name: &str,
    mode: &str,
    turns: Vec<Vec<Content>>,
) -> Moving<'a> {
    moving_after(100, boot, name, mode, turns)
}

/// As [`moving`], but the shell moves a call after `ms`.
fn moving_after<'a>(
    ms: u64,
    boot: &'a mut Boot,
    name: &str,
    mode: &str,
    turns: Vec<Vec<Content>>,
) -> Moving<'a> {
    // Each test's folder is its own: they run at once, and the peer is let answer by a file there.
    let dir = Scratch::new(&format!("mcp-move-{name}"));
    let provider = anthropic().turns(turns).shared();
    let (conversation, _) = talk(chat(std::slice::from_ref(&provider)));
    let ran = Arc::new(Mutex::new(Vec::new()));
    let files = Arc::new(Mutex::new(Vec::new()));
    let ended = Arc::new(Mutex::new(Vec::new()));
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: ran.clone(),
        held: None,
        files: files.clone(),
        ended: ended.clone(),
    });
    let mut policy = allow_bash();
    for tool in TOOLS {
        let rule = Rule::parse(&format!("mcp__peer__{tool}")).unwrap();
        policy.allow(rule, Source::CliArg);
    }
    let actions = Actions::new(policy, read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell)
        .with_shell_mcp(ShellMcp {
            delay: Some(Duration::from_millis(ms)),
            tasks: Tasks::Apart,
        });
    let judgement = actions.judgement();
    let actions = Arc::new(Mutex::new(actions));
    let save_rule: SaveRule = Box::new(|_: &Rule| {});
    let mut shell = shell(boot, conversation.with_actions(actions, save_rule));
    shell.login_recording(provider.id());
    shell.transcript.clear();
    let config = mcp::StdioConfig {
        command: std::env::current_exe().unwrap().display().to_string(),
        args: [
            "--exact",
            concat!(module_path!(), "::moving_peer")
                .split_once("::")
                .unwrap()
                .1,
            "--nocapture",
            "--quiet",
        ]
        .map(String::from)
        .to_vec(),
        env: [("RYUZI_TEST_MOVING_PEER".into(), mode.into())].into(),
    };
    let servers = if mode == "http" {
        let file = dir.0.join("mcp.json");
        let server = json!({"type":"http","url":listening_peer(&dir.0)});
        fs::write(&file, json!({"mcpServers":{"peer":server}}).to_string()).unwrap();
        let servers = mcp::config(file.to_str()).unwrap();
        mcp::Startup::shell_servers(Default::default(), vec![], Default::default(), servers)
    } else {
        vec![("peer".to_owned(), config).into()]
    };
    let (startup, shutdown) = mcp::Startup::begin(servers, &dir.0);
    shell.conversation.mcp_startup = Some((startup, Vec::new()));
    shell.wait(|shell| shell.conversation.mcp_startup.is_none());
    shell.transcript.clear();
    let record = ToolRecord {
        provider,
        judgement,
        ran,
        rules: Arc::default(),
        files,
        ended,
    };
    Moving {
        shell,
        record,
        dir,
        _shutdown: shutdown,
    }
}

impl Moving<'_> {
    /// Lets the server answer the call of `text`.
    fn release(&self, text: &str) {
        fs::write(self.dir.0.join(format!("release-{text}")), "").unwrap();
    }

    fn received(&self, method: &str) -> Vec<Value> {
        let log = fs::read_to_string(self.dir.0.join("peer.jsonl")).unwrap_or_default();
        log.lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|message| message["method"] == method)
            .collect()
    }

    fn row(&self, part: &str) -> String {
        let screen = self.shell.screen();
        let row = screen.iter().find(|row| row.contains(part));
        row.unwrap_or_else(|| panic!("no {part:?}: {screen:#?}"))
            .clone()
    }

    /// The task ID the open detail names.
    fn task_id(&self) -> String {
        let row = self.row("  Task:");
        row.split_whitespace().last().unwrap().to_owned()
    }

    /// Checks the panel against the recorded screen `label` of `case`, from its rule to the
    /// bottom, with the recorded task IDs `ids` in place of their placeholders and every time
    /// read as N.
    fn panel(&self, case: &Value, label: &str, ids: &[(&str, &str)]) {
        let rows = recorded(case, label);
        let top = rows.iter().find(|(_, row)| row.starts_with('▔')).unwrap().0;
        let screen = self.shell.screen();
        for (at, shown) in screen.iter().enumerate().take(40).skip(top + 1) {
            let want = rows.iter().find(|(row, _)| *row == at);
            let mut want = want.map_or(String::new(), |(_, row)| row.clone());
            for (placeholder, id) in ids {
                want = want.replace(placeholder, id);
            }
            assert_eq!(timeless(shown), timeless(&want), "{label} row {at}");
        }
    }

    /// Checks that each row of the conversation in the recorded screen `label` of `case` is
    /// shown, with `id` in place of the recorded task ID, and a completion row by what follows
    /// its clock.
    fn shows(&self, case: &Value, label: &str, id: &str) {
        let screen = self.shell.screen();
        for (at, row) in recorded(case, label) {
            let row = row.replace("{taskId}", id);
            let end = row.split_once("{clock}").map_or(&*row, |(_, end)| end);
            if at < 30 {
                let shown = screen.iter().any(|row| row.ends_with(end));
                assert!(shown, "{label} row {at} {row:?}: {screen:#?}");
            }
        }
    }

    fn footer(&self) -> String {
        self.shell.screen()[39].clone()
    }
}

/// `row` with the number of a time read as N, in the rows that tell one.
fn timeless(row: &str) -> String {
    if !row.starts_with("  Runtime:") && !row.starts_with("  Uptime:") {
        return row.to_owned();
    }
    let (label, value) = row.split_at(row.find(|c: char| c.is_ascii_digit()).unwrap_or(row.len()));
    let rest = value.trim_start_matches(|c: char| c.is_ascii_digit());
    format!("{label}N{rest}")
}

pub(super) fn slow(id: &str, text: &str) -> Vec<Content> {
    call(id, "slow", text)
}

fn call(id: &str, tool: &str, text: &str) -> Vec<Content> {
    let tool = format!("mcp__peer__{tool}");
    vec![tool_call(id, &tool, json!({ "text": text }))]
}

fn one_call() -> Vec<Vec<Content>> {
    vec![
        slow("toolu_one", "one"),
        text("Started."),
        text("Noted."),
        text("Ack."),
    ]
}

/// The messages of the last request the Provider took, after the first `from` of them.
fn sent(record: &ToolRecord) -> Vec<Message> {
    record.provider.requests().last().unwrap().messages.clone()
}

fn texts(messages: &[Message]) -> String {
    format!("{messages:?}")
}

/// detail-keys: the move's rows, the footer and its focus, the detail, the list it goes back to
/// with Esc, the row of earlier work, and the answer's notification after which /tasks is empty.
#[test]
fn a_moved_call_is_listed_and_its_end_told() {
    let recording = case("detail-keys");
    let mut boot = Boot::default();
    let mut moved = moving(&mut boot, "told", "none", one_call());
    moved.shell.prompt("Run the slow tool.");
    let screen = moved.shell.screen();
    assert!(
        screen.iter().any(|row| row == "  Called peer"),
        "{screen:#?}"
    );
    assert!(moved.row("✻ ").ends_with(" · 1 MCP task still running"));
    let footer = moved.footer();
    assert!(footer.ends_with(" · 1 MCP task · ↓ to manage"), "{footer}");
    moved.shell.key(Key::Down);
    let footer = moved.footer();
    assert!(
        footer.ends_with(" · 1 MCP task · enter to view tasks"),
        "{footer}"
    );
    moved.shell.key(Key::Enter);
    let id = moved.task_id();
    let ids = [("{taskId:8}", &id[..8]), ("{taskId}", &id)];
    moved.panel(&recording, "detail", &ids);
    moved.shell.key(Key::Esc);
    moved.panel(&recording, "esc", &ids);
    moved.shell.key(Key::Down);
    moved.panel(&recording, "down", &ids);
    moved.shell.key(Key::Enter);
    moved.panel(&recording, "enter", &ids);
    moved.shell.key(Key::Esc);
    assert!(!moved.shell.conversation.modal());

    moved.release("one");
    moved.shell.wait(|shell| {
        shell.screen().iter().any(|row| row == "● Noted.") && !shell.conversation.busy()
    });
    let summary = format!("● MCP task {id} (peer/slow) completed.");
    let screen = moved.shell.screen();
    assert!(screen.contains(&summary), "{screen:#?}");
    let running = screen.iter().any(|row| row.contains("still running"));
    assert!(!running, "{screen:#?}");
    let told = texts(&sent(&moved.record));
    assert!(told.contains(&format!("<task-id>{id}</task-id>")), "{told}");
    assert!(told.contains("slow done: one"), "{told}");
    moved.shell.enter("/tasks");
    moved.panel(&case("slow"), "after-list", &[]);
}

/// http: so is an HTTP server's call.
#[test]
fn an_http_servers_moved_call_is_counted_and_its_end_told() {
    let recording = case("http");
    let mut boot = Boot::default();
    let mut moved = moving(&mut boot, "http", "http", one_call());
    moved.shell.prompt("Run the tools.");
    moved.shows(&recording, "moved", "");
    let footer = moved.footer();
    assert!(footer.ends_with(" · 1 MCP task · ↓ to manage"), "{footer}");
    moved.shell.enter("/tasks");
    let id = moved.task_id();
    moved.shell.key(Key::Esc);
    moved.release("one");
    moved.shell.wait(|shell| {
        shell.screen().iter().any(|row| row == "● Noted.") && !shell.conversation.busy()
    });
    moved.shows(&recording, "done", &id);
    let told = texts(&sent(&moved.record));
    assert!(told.contains(&format!("<task-id>{id}</task-id>")), "{told}");
    assert!(told.contains("slow done: one"), "{told}");
}

/// stdio-beside and http-beside: a call to the same server is sent at once and answered beside
/// the moved one, which is never answered and alone runs on. The recording counts the two calls
/// in one row, `Called peer 2 times`, which Ryuzi does not (R36's gap).
#[test]
fn a_call_is_answered_beside_a_moved_one() {
    for (name, mode) in [("stdio-beside", "none"), ("http-beside", "http")] {
        let mut boot = Boot::default();
        let turns = vec![
            call("toolu_one", "hold", "one"),
            call("toolu_two", "quick", "two"),
            text("Started."),
        ];
        // The quick call is answered before it would move, on a loaded machine too.
        let mut moved = moving_after(2000, &mut boot, name, mode, turns);
        moved.shell.prompt("Run the tools.");
        let done = moved.row("✻ ");
        assert!(done.ends_with(" · 1 MCP task still running"), "{done}");
        let footer = moved.footer();
        assert!(footer.ends_with(" · 1 MCP task · ↓ to manage"), "{footer}");
        let told = texts(&sent(&moved.record));
        assert!(told.contains("quick done: two"), "{name}: {told}");
        assert_eq!(moved.received("tools/call").len(), 2);
        assert!(moved.received("notifications/cancelled").is_empty());
    }
}

/// stop, http-stop and task-stop: x in the detail stops the call, the panel says nothing runs,
/// the completion row loses its tail, and the next prompt shows the row and tells the Model.
#[test]
fn x_stops_a_moved_call_and_the_next_prompt_tells_it() {
    for (name, mode, tool) in [
        ("stop", "none", "slow"),
        ("http-stop", "http", "hold"),
        ("task-stop", "tasks", "slow"),
    ] {
        let recording = case(name);
        let mut boot = Boot::default();
        let mut turns = one_call();
        turns[0] = call("toolu_one", tool, "one");
        let mut moved = moving(&mut boot, name, mode, turns);
        moved.shell.prompt("Run the slow tool.");
        moved.shell.enter("/tasks");
        let id = moved.task_id();
        moved.panel(&recording, "detail", &[("{taskId}", &id)]);
        moved.shell.key(Key::Char('x'));
        moved.panel(&recording, "x", &[]);
        let screen = moved.shell.screen();
        let running = screen.iter().any(|row| row.contains("still running"));
        assert!(!running, "{name}: {screen:#?}");
        match mode {
            "tasks" => moved
                .shell
                .wait(|_| !moved_received(&moved.dir, "tasks/cancel").is_empty()),
            _ => moved
                .shell
                .wait(|_| !moved_received(&moved.dir, "notifications/cancelled").is_empty()),
        }
        if mode != "tasks" {
            let told = moved.received("notifications/cancelled");
            let reason = &told[0]["params"]["reason"];
            assert_eq!(reason, "AbortError: The operation was aborted.");
            let call = &moved.received("tools/call")[0]["id"];
            assert_eq!(&told[0]["params"]["requestId"], call);
        } else {
            assert_eq!(
                moved.received("tasks/cancel")[0]["params"]["taskId"],
                "peer-task-1"
            );
        }
        moved.shell.key(Key::Esc);
        moved.shell.prompt("Status?");
        let screen = moved.shell.screen();
        let prompt = screen.iter().position(|row| row == "❯ Status?").unwrap();
        let done = recorded(&recording, "done");
        let want: Vec<_> = done
            .iter()
            .filter(|(at, _)| matches!(at, 20 | 21))
            .map(|(_, row)| row.clone())
            .collect();
        let shown = &screen[prompt + 2..prompt + 4];
        // How long the task ran, and with it the word for its unit, is the computer's to say.
        let timeless = |row: &str| {
            let row = row.replace(" second after", " seconds after");
            let start = row.find("That was ").map(|at| at + "That was ".len());
            start.map_or(row.to_owned(), |at| {
                let rest = row[at..].trim_start_matches(|c: char| c.is_ascii_digit());
                format!("{}N{rest}", &row[..at])
            })
        };
        let shown: Vec<_> = shown.iter().map(|row| timeless(row)).collect();
        let want: Vec<_> = want.iter().map(|row| timeless(row)).collect();
        assert_eq!(shown, want, "{name}: {screen:#?}");
        let messages = sent(&moved.record);
        let at = messages
            .iter()
            .rposition(|m| matches!(m, Message::User(text) if text == "Status?"))
            .expect("the prompt");
        let told = texts(&messages[at + 1..]);
        assert!(told.contains("<status>killed</status>"), "{told}");
        assert!(told.contains(&format!("<task-id>{id}</task-id>")), "{told}");
        assert!(
            told.contains("<tool-use-id>toolu_one</tool-use-id>"),
            "{told}"
        );
    }
}

fn moved_received(dir: &Scratch, method: &str) -> Vec<Value> {
    let log = fs::read_to_string(dir.0.join("peer.jsonl")).unwrap_or_default();
    log.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| message["method"] == method)
        .collect()
}

/// two: two server Tasks moved at once, listed newest first by the server's IDs, each with its
/// own detail; one completes and its end names the server's ID (task-quick).
#[test]
fn two_server_tasks_are_listed_newest_first() {
    let recording = case("two");
    let mut boot = Boot::default();
    let turns = vec![
        slow("toolu_one", "one"),
        slow("toolu_two", "two"),
        text("Started."),
        text("Noted."),
    ];
    let mut moved = moving(&mut boot, "two", "tasks", turns);
    moved.shell.prompt("Run the slow tool.");
    assert!(moved.row("✻ ").ends_with(" · 2 MCP tasks still running"));
    let footer = moved.footer();
    assert!(footer.ends_with(" · 2 MCP tasks · ↓ to manage"), "{footer}");
    moved.shell.enter("/tasks");
    moved.panel(&recording, "list", &[]);
    moved.shell.key(Key::Enter);
    let second = moved.task_id();
    moved.panel(&recording, "enter", &[("{taskId2}", &second)]);
    moved.shell.key(Key::Left);
    moved.shell.key(Key::Down);
    moved.panel(&recording, "down", &[]);
    moved.shell.key(Key::Enter);
    let first = moved.task_id();
    assert_ne!(first, second);
    moved.panel(&recording, "enter2", &[("{taskId}", &first)]);
    moved.shell.key(Key::Esc);
    moved.shell.key(Key::Esc);
    assert!(!moved.shell.conversation.modal());

    moved.release("one");
    moved.shell.wait(|shell| {
        shell.screen().iter().any(|row| row == "● Noted.") && !shell.conversation.busy()
    });
    let screen = moved.shell.screen();
    let summary = "● MCP task peer-task-1 (peer/slow) completed.";
    assert!(screen.iter().any(|row| row == summary), "{screen:#?}");
    // The row from before the end loses its tail; the one after its Turn counts what is left
    // (the recording's mixed case, once its command ends).
    let rows: Vec<_> = screen.iter().filter(|row| row.starts_with("✻ ")).collect();
    let tails: Vec<_> = rows
        .iter()
        .map(|row| row.contains("still running"))
        .collect();
    assert_eq!(tails, [false, true], "{screen:#?}");
    assert!(rows[1].ends_with(" · 1 MCP task still running"), "{rows:?}");
    let footer = moved.footer();
    assert!(footer.ends_with(" · 1 MCP task · ↓ to manage"), "{footer}");
}

/// stdio-stop-one: x stops one of two moved calls, and the completion row counts the other.
#[test]
fn the_completion_row_counts_the_call_left_of_two() {
    let recording = case("stdio-stop-one");
    let mut boot = Boot::default();
    let turns = vec![
        slow("toolu_one", "one"),
        slow("toolu_two", "two"),
        text("Started."),
    ];
    let mut moved = moving(&mut boot, "stop-one", "none", turns);
    moved.shell.prompt("Run the tools.");
    let ends_as = |moved: &Moving, label| {
        let recorded = recorded(&recording, label);
        let mut rows = recorded.iter().map(|(_, row)| row);
        let row = rows.find(|row| row.starts_with("✻ ")).unwrap();
        let end = row.split_once("{clock}").unwrap().1;
        assert!(end.ends_with(" still running"), "{label}: {row}");
        let shown = moved.row("✻ ");
        assert!(shown.ends_with(end), "{label}: {shown}");
    };
    ends_as(&moved, "moved");
    moved.shell.enter("/tasks");
    ends_as(&moved, "list");
    moved.shell.key(Key::Char('x'));
    ends_as(&moved, "x");
    moved.shell.key(Key::Esc);
    ends_as(&moved, "closed");
}

/// mixed: a background command and a moved call are counted together, listed in their own
/// sections, and each opens its own detail.
#[test]
fn a_command_and_a_moved_call_are_counted_together() {
    let recording = case("mixed");
    let mut boot = Boot::default();
    let bash = json!({"command":"sleep 40","description":"Wait a while","run_in_background":true});
    let turns = vec![
        vec![tool_call("toolu_bash", "Bash", bash)],
        slow("toolu_one", "one"),
        text("Started."),
        text("Ack."),
    ];
    let mut moved = moving(&mut boot, "mixed", "none", turns);
    moved.shell.prompt("Run the slow tool.");
    assert!(moved
        .row("✻ ")
        .ends_with(" · 2 background tasks still running"));
    let footer = moved.footer();
    assert!(
        footer.ends_with(" · 2 background tasks · ↓ to manage"),
        "{footer}"
    );
    moved.shell.enter("/tasks");
    moved.shell.key(Key::Down);
    moved.shell.key(Key::Enter);
    let id = moved.task_id();
    moved.panel(&recording, "enter2", &[("{taskId}", &id)]);
    let ids = [("{taskId:8}", &id[..8])];
    moved.shell.key(Key::Left);
    moved.panel(&recording, "esc", &ids);
    moved.shell.key(Key::Up);
    moved.panel(&recording, "list", &ids);
    moved.shell.key(Key::Enter);
    assert!(moved
        .shell
        .screen()
        .iter()
        .any(|row| row == "  Wait a while"));
    moved.shell.key(Key::Left);
    moved.panel(&recording, "back", &ids);
}

/// exit-stop: the exit dialog lists the moved call; leaving tells the server nothing.
#[test]
fn the_exit_dialog_lists_a_moved_call() {
    let recording = case("exit-stop");
    let mut boot = Boot::default();
    let mut moved = moving(&mut boot, "exit", "none", one_call());
    exit_kinds::keep(&mut moved.shell, &moved.dir);
    moved.shell.prompt("Run the slow tool.");
    moved.shell.key(Key::CtrlC);
    moved.shell.key(Key::CtrlC);
    let want = exit_kinds::question(&recorded(&recording, "asked"));
    assert!(want.iter().any(|row| row.starts_with("  MCP task · ")));
    let screen = moved.shell.screen();
    assert_eq!(screen[HEIGHT - want.len()..], want);
}
