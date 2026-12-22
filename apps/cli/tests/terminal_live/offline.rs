//! The same driver and binary as AS6, with both destinations on loopback.
use super::*;
use flate2::read::GzDecoder;
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

const KEY: &str = "test-go-key-0001";
const LIMIT: &str = "FreeUsageLimitError";

pub(super) fn free_only(turns: Turns<'_>) {
    eprintln!("Offline terminal gate on loopback. Live proof requires --ignored.");
    let mut server = Script::default();
    server.run(turns, None).0.unwrap();
    assert_eq!(server.free.len(), turns.len());
    assert_eq!(server.go_catalogs, 0);
}

fn priced(id: &str, api: &str, input: u32, output: u32) -> Value {
    json!({"id":id,"recommended_api":api,
        "cost":{"text":{"input":{"price":input},"output":{"price":output}}}})
}

fn reply(socket: &mut TcpStream, status: u16, mime: &str, body: String) {
    write!(socket,"HTTP/1.1 {status} reply\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nx-should-retry: false\r\nRetry-After: 3600\r\n\r\n{body}",body.len()).unwrap();
}

fn request(socket: &TcpStream) -> (String, String, String) {
    let mut reader = BufReader::new(socket);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert_ne!(reader.read_line(&mut head).unwrap(), 0);
    }
    let length = head
        .lines()
        .find_map(|s| s.strip_prefix("Content-Length: "))
        .map_or(0, |s| s.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    if body.starts_with(&[31, 139]) {
        let mut decoded = Vec::new();
        GzDecoder::new(&body[..]).read_to_end(&mut decoded).unwrap();
        body = decoded;
    }
    let path = head.split_whitespace().nth(1).unwrap().to_owned();
    (path, head, String::from_utf8(body).unwrap())
}

fn with_listing<T>(rows: Vec<Value>, read: impl FnOnce(u16) -> T) -> T {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            let (mut socket, _) = listener.accept().unwrap();
            let (path, head, _) = request(&socket);
            assert_eq!(path, "/inference/go/v1/models");
            assert!(!head.contains("Authorization:"));
            reply(
                &mut socket,
                200,
                "application/json",
                json!({"object":"list","data":rows}).to_string(),
            );
        });
        read(listener.local_addr().unwrap().port())
    })
}

fn listed(rows: Vec<Value>) -> Vec<go::Model> {
    with_listing(rows, |port| {
        let effort = catalog::Effort::default();
        effort.go_loopback(port);
        effort.discover_go(&Default::default()).unwrap()
    })
}

#[test]
fn offline_snapshot_uses_the_priced_row_when_ids_repeat() {
    let rows = vec![
        json!({"id":"shared","recommended_api":"messages"}),
        priced("shared", "chat-completions", 1, 1),
    ];
    let plan = with_listing(rows, |port| Plan::go(Some(port), CHAT).unwrap());
    assert_eq!(plan.models[0].1, "chat");
    let listed: Value = serde_json::from_str(&plan.listing).unwrap();
    assert!(listed[0]["api"]["chat-completions"].is_object());
}

#[test]
fn offline_go_ranks_selected_api_small_class_total_then_source_order() {
    let mut selected = priced("fast-MiNi", "responses", 0, 1);
    selected["api"] = json!({"messages":{}, "responses":{}});
    let mut family = priced("Z", "messages", 2, 2);
    family["family"] = json!("GPT-LUNA");
    let mut unknown = priced("no-lite", "messages", 1, 0);
    unknown["cost"]["text"]["input"]["price"] = json!(-1);
    let mut rows = vec![
        json!({"id":"unknown-haiku","recommended_api":"messages"}),
        unknown,
        selected,
        priced("flashlight", "messages", 0, 1),
        priced("costly-SMALL", "messages", 1, 5),
        family,
        priced("A/Flash", "messages", 3, 1),
    ];
    let models = listed(rows.clone());
    assert_eq!(go_pick(&models, "messages", None).unwrap().0.id, "Z");
    assert_eq!(
        go_pick(&models, "messages", Some("Z")).unwrap().0.id,
        "A/Flash"
    );
    let (model, api) = go_pick(&models, "chat", None).unwrap();
    assert_eq!((model.id.as_str(), api), ("fast-MiNi", "responses"));
    rows.reverse();
    assert_eq!(
        go_pick(&listed(rows), "messages", None).unwrap().0.id,
        "A/Flash"
    );
}

#[test]
fn offline_format_beats_size_and_a_switch_needs_another_priced_id() {
    let models = listed(vec![
        priced("large", "messages", 9, 9),
        priced("mini", "generate-content", 0, 1),
    ]);
    assert_eq!(go_pick(&models, "messages", None).unwrap().0.id, "large");
    assert_eq!(
        go_pick(&models, "chat", Some("large")).unwrap().1,
        "generate-content"
    );
    let models = listed(vec![
        priced("one", "messages", 1, 1),
        priced("one", "chat-completions", 1, 1),
        json!({"id":"unknown"}),
    ]);
    assert!(go_pick(&models, "chat", Some("one"))
        .unwrap_err()
        .contains("distinct"));
    assert!(
        go_pick(&listed(vec![json!({"id":"unknown"})]), "chat", None)
            .unwrap_err()
            .contains("priced")
    );
}

#[test]
fn offline_go_never_picks_a_free_model_for_paid_proof() {
    let models = listed(vec![
        priced("gift-mini", "messages", 0, 0),
        priced("large", "messages", 9, 9),
    ]);
    assert_eq!(go_pick(&models, "messages", None).unwrap().0.id, "large");
    assert!(go_pick(&models, "messages", Some("large")).is_err());
}

#[derive(Default)]
struct Script {
    stream_error: bool,
    refusal: Option<(usize, u16, &'static str)>,
    catalog_error: bool,
    go_error: bool,
    one_model: bool,
    only_chat: bool,
    free: Vec<String>,
    go: Vec<String>,
    go_catalogs: usize,
    /// The bodies of the title requests, which the shell sends beside each Turn.
    titles: Vec<Value>,
}

impl Script {
    fn limited(turn: usize) -> Self {
        Self {
            refusal: Some((turn, 429, LIMIT)),
            ..Self::default()
        }
    }

    fn answer(&mut self, mut socket: TcpStream) {
        socket.set_nonblocking(false).unwrap();
        let (path, head, body) = request(&socket);
        let paid = path.starts_with("/inference/go/");
        // Free inference keeps the product's lane identity (ADR 0017), which the live
        // lane needs. Catalogs and every Go request carry Ryuzi's own.
        let identity = if paid || path.ends_with("/models") {
            vec![format!("User-Agent: ryuzi/{VERSION}")]
        } else {
            vec![
                "User-Agent: opencode/latest/2.0.26/cli\r\n".into(),
                "x-opencode-client: cli\r\n".into(),
            ]
        };
        assert!(identity.iter().all(|line| head.contains(line)), "{path}");
        if path.ends_with("/models") {
            assert!(!head.contains(KEY));
            if !paid && self.catalog_error {
                return refuse(&mut socket, 429, LIMIT);
            }
            let mut rows = if paid {
                self.go_catalogs += 1;
                assert!(!self.free.is_empty());
                vec![
                    priced("Z-mini", "chat-completions", 1, 1),
                    priced("A-big", "chat-completions", 1, 1),
                ]
            } else {
                assert_eq!(path, "/zen/v1/models");
                if self.stream_error {
                    vec![json!({"id":"stream","free":true,"format":"responses"})]
                } else {
                    vec![
                        json!({"id":"Z-chat","free":true,"format":"chat"}),
                        json!({"id":"A-chat","free":true,"format":"chat"}),
                    ]
                }
            };
            if !self.only_chat {
                rows.push(if paid {
                    priced("G-haiku", "messages", 2, 2)
                } else {
                    json!({"id":"F-msg","free":true,"format":"messages"})
                });
            }
            if paid && self.one_model {
                rows.truncate(1);
            }
            return reply(
                &mut socket,
                200,
                "application/json",
                json!({"object":"list","data":rows}).to_string(),
            );
        }
        // The Session's title request shares the Model of the Turn, and the Free route sends
        // its own tool list with it, so the request is told by its prompt. It is no Turn: it is
        // never refused or waited on, and no check may count it, since the Turn can end before
        // its thread sends it.
        let sent: Value = serde_json::from_str(&body).unwrap();
        if body.contains("Name this conversation in a few words") {
            assert!(!body.contains(KEY));
            self.titles.push(sent);
            return reply(
                &mut socket,
                200,
                "text/event-stream",
                "data: [DONE]\n\n".into(),
            );
        }
        if self.stream_error && !paid {
            assert!(path.ends_with("/responses"));
            self.free.push("stream".into());
            thread::sleep(Duration::from_millis(350));
            let data = json!({"type":"error","error":{"code":LIMIT,"message":"rate limit"}});
            return reply(
                &mut socket,
                200,
                "text/event-stream",
                format!("data: {data}\n\n"),
            );
        }
        let msg = path.ends_with("/messages");
        assert!(msg || path.ends_with("/chat/completions"), "{path}");
        let model = serde_json::from_str::<Value>(&body).unwrap()["model"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(msg, matches!(model.as_str(), "F-msg" | "G-haiku"));
        assert!(!body.contains(KEY));
        // Let the terminal draw the busy footer before the response.
        thread::sleep(Duration::from_millis(350));
        if paid {
            assert!(
                head.contains(&format!(" {KEY}\r\n"))
                    || head.contains(&format!("Bearer {KEY}\r\n"))
            );
            assert!(!body.contains("Free reply"));
            self.go.push(model);
            if self.go_error {
                return refuse(&mut socket, 429, "GoUsageLimitError");
            }
        } else {
            assert!(!head.contains(KEY));
            self.free.push(model);
            if let Some((turn, status, kind)) = self.refusal {
                if turn == self.free.len() {
                    return refuse(&mut socket, status, kind);
                }
            }
        }
        let text = if paid { "Go reply" } else { "Free reply" };
        let events = if msg {
            vec![
                json!({"type":"message_start","message":{"id":"msg_test","usage":{"input_tokens":8}}}),
                json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
                json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":text}}),
                json!({"type":"content_block_stop","index":0}),
                json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}}),
                json!({"type":"message_stop"}),
            ].into_iter().map(|v| format!("event: {}\ndata: {v}\n\n",v["type"].as_str().unwrap())).collect()
        } else {
            let delta = json!({"choices":[{"delta":{"content":text},"finish_reason":"stop"}]});
            format!("data: {delta}\n\ndata: [DONE]\n\n")
        };
        reply(&mut socket, 200, "text/event-stream", events);
    }

    fn run(&mut self, turns: &[(&str, &str)], key: Option<&str>) -> (Result<(), String>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut log = String::new();
        let profiles = probes();
        let result = thread::scope(|scope| {
            let task = scope.spawn(|| {
                scenario(
                    turns,
                    Some(port),
                    || key.map(str::to_owned),
                    &mut |line| {
                        log.push_str(line);
                        log.push('\n');
                    },
                    |paid| &profiles[paid as usize],
                )
            });
            while !task.is_finished() {
                match listener.accept() {
                    Ok((socket, _)) => self.answer(socket),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5))
                    }
                    Err(e) => panic!("{e}"),
                }
            }
            task.join().unwrap()
        });
        assert!(!log.contains(KEY) && !format!("{result:?}").contains(KEY));
        for title in &self.titles {
            let text = title.to_string();
            assert!(text.contains("Name this conversation"), "{text}");
            assert!(
                turns.iter().any(|(prompt, _)| text.contains(prompt)),
                "{text}"
            );
        }
        if !self.free.is_empty() {
            let journal = check_files(&profiles[0], false);
            assert_eq!(
                journal
                    .lines()
                    .filter(|s| s.contains("\"type\":\"user\"") && s.contains("\"model\":"))
                    .count(),
                self.free.len()
            );
        }
        if !self.go.is_empty() {
            let journal = check_files(&profiles[1], true);
            if !self.go_error {
                assert!(journal.contains("Go reply"));
                for &(prompt, _) in turns {
                    assert!(journal.contains(prompt));
                }
                for model in &self.go {
                    assert!(journal.contains(&format!("opencode-go::{model}")));
                }
            }
        }
        (result, log)
    }
}

fn refuse(socket: &mut TcpStream, status: u16, kind: &str) {
    if kind == "bare" {
        return reply(socket, status, "application/json", json!(LIMIT).to_string());
    }
    let message = if kind == "Other" {
        "FreeUsageLimitError"
    } else {
        "limit"
    };
    reply(
        socket,
        status,
        "application/json",
        json!({"error":{"type":kind,"message":message}}).to_string(),
    );
}

#[test]
fn offline_a_stream_error_on_http_200_cannot_authorize_go() {
    let mut server = Script {
        stream_error: true,
        only_chat: true,
        ..Script::default()
    };
    let (result, _) = server.run(CHAT, Some(KEY));
    assert_eq!(server.go_catalogs, 0);
    assert!(server.go.is_empty());
    assert!(result.is_err());
}

#[test]
fn offline_a_bare_json_string_is_not_a_structured_refusal() {
    let mut server = Script {
        refusal: Some((1, 429, "bare")),
        ..Script::default()
    };
    let (result, _) = server.run(CHAT, Some(KEY));
    assert_eq!(server.go_catalogs, 0);
    assert!(server.go.is_empty());
    assert!(result.unwrap_err().contains("429"));
}

#[test]
fn offline_free_success_keeps_catalog_order_and_never_contacts_go() {
    let mut server = Script::default();
    let (result, log) = server.run(SWITCH, Some(KEY));
    result.unwrap();
    assert_eq!(server.free, ["F-msg", "F-msg", "Z-chat"]);
    assert_eq!(server.go_catalogs, 0);
    assert!(server.go.is_empty());
    assert!(log.contains("opencode-free::Z-chat (chat)"), "{log}");
}

#[test]
fn offline_text_spoof_generic_limit_forbidden_timeout_and_catalog_error_stay_on_free() {
    for (status, kind) in [
        (429, "Other"),
        (429, "RateLimitError"),
        (403, LIMIT),
        (408, LIMIT),
        (0, LIMIT),
    ] {
        let mut server = Script {
            refusal: Some((1, status, kind)),
            catalog_error: status == 0,
            ..Script::default()
        };
        let (result, _) = server.run(CHAT, Some(KEY));
        let error = result.unwrap_err();
        assert!(
            error.contains(if status == 0 {
                "catalog"
            } else {
                "opencode-free::Z-chat"
            }),
            "{error}"
        );
        assert_eq!(server.go_catalogs, 0);
        assert!(server.go.is_empty());
    }
}

#[test]
fn offline_absent_and_blank_keys_leave_the_final_free_refusal_and_wait() {
    for key in [None, Some(" \t ")] {
        let mut server = Script::limited(2);
        let (result, log) = server.run(SWITCH, key);
        let error = result.unwrap_err();
        assert!(
            error.contains(LIMIT) && error.contains("429") && error.contains("3600"),
            "{error}"
        );
        assert!(log.contains(LIMIT) && log.contains("3600"), "{log}");
        assert_eq!(server.free, ["F-msg", "F-msg"]);
        assert_eq!(server.go_catalogs, 0);
        assert!(server.go.is_empty());
    }
}

#[test]
fn offline_restarts_all_three_prompts_at_every_refusal_position() {
    for turn in 1..=3 {
        let mut server = Script::limited(turn);
        let (result, log) = server.run(SWITCH, Some(KEY));
        result.unwrap();
        assert_eq!(server.free, ["F-msg", "F-msg", "Z-chat"][..turn]);
        assert_eq!(server.go, ["G-haiku", "G-haiku", "Z-mini"]);
        assert!(
            log.contains("opencode-go::G-haiku (messages)")
                && log.contains("opencode-go::Z-mini (chat)"),
            "{log}"
        );
        assert_eq!(log.contains("opencode-free::Z-chat"), turn == 3, "{log}");
    }
}

#[test]
fn offline_replays_both_single_prompts() {
    for (turns, first, next) in [(CHAT, "Z-chat", "Z-mini"), (MESSAGES, "F-msg", "G-haiku")] {
        let mut server = Script::limited(1);
        server.run(turns, Some(KEY)).0.unwrap();
        assert_eq!(server.free, [first]);
        assert_eq!(server.go, [next]);
    }
}

#[test]
fn offline_missing_format_and_both_failures_are_reported_once() {
    for insufficient in [true, false] {
        let mut server = Script {
            only_chat: true,
            one_model: insufficient,
            go_error: true,
            ..Script::limited(1)
        };
        let (result, log) = server.run(SWITCH, Some(KEY));
        let error = result.unwrap_err();
        let cause = if insufficient {
            "distinct"
        } else {
            "GoUsageLimitError"
        };
        assert!(error.contains(LIMIT) && error.contains(cause), "{error}");
        assert!(
            log.contains("missing messages") && log.contains("opencode-free::Z-chat (chat)"),
            "{log}"
        );
        if insufficient {
            assert!(server.go.is_empty());
        } else {
            assert!(
                log.contains("opencode-go::Z-mini (chat)") && log.contains("429"),
                "{log}"
            );
            assert_eq!(server.go, ["Z-mini"]);
        }
    }
}

fn probes() -> [Probe; 2] {
    use ryuzi_engine::adapters::output::credentials::{Change, Dpapi, Protected};
    use ryuzi_engine::application::chat::Credential;
    let free = Probe::new();
    let go = Probe::new();
    Protected::at(Some(free.profile.join("credentials.json")), Dpapi)
        .change(
            "opencode-go",
            Change::Add(
                "saved",
                &Credential::api_key("test-go-key-unrelated"),
                false,
            ),
        )
        .unwrap();
    go.write_settings(&json!({"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command",
        "command":"if test -n \"$RYUZI_LIVE_OPENCODE_GO_KEY\"; then echo inherited; else echo clean; fi > lane-tool.txt"
    }]}]}}).to_string());
    [free, go]
}

fn check_files(probe: &Probe, paid: bool) -> String {
    let root = probe.profile.parent().unwrap();
    let mut scenarios = 0;
    let mut journal = String::new();
    for name in tree(root) {
        let path = root.join(&name);
        if !path.is_file() || name.ends_with("credentials.json") {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        assert!(
            !bytes.windows(KEY.len()).any(|b| b == KEY.as_bytes()),
            "key in {name}"
        );
        if name.ends_with("/scenario.json") {
            scenarios += 1;
            let scenario: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(scenario["size"], json!({"columns":120,"rows":40}));
            assert_eq!(
                scenario["inheritEnv"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("RYUZI_LIVE_OPENCODE_GO_KEY")),
                paid
            );
            assert!(scenario["env"].get("RYUZI_LIVE_OPENCODE_GO_KEY").is_none());
            assert!(scenario["args"][1].as_str().unwrap().starts_with(if paid {
                "opencode-go::"
            } else {
                "opencode-free::"
            }));
        }
        if name.starts_with("profile/projects/") && name.ends_with(".jsonl") {
            assert!(journal.is_empty());
            journal = String::from_utf8(bytes).unwrap();
        }
    }
    assert_eq!(scenarios, 2);
    if paid {
        assert!(!probe.profile.join("credentials.json").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("ws/lane-tool.txt"))
                .unwrap()
                .trim(),
            "clean"
        );
        assert!(!journal.contains("Free reply"));
        assert!(!journal.contains("opencode-free::"));
    }
    journal
}
