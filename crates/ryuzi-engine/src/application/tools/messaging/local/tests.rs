use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use super::*;

const OWN: &str = r"\\.\pipe\LOCAL\ryuzi-msg-own";
const BETA: &str = r"\\.\pipe\LOCAL\ryuzi-msg-beta";

/// A port that keeps what it is asked to send, and can fail a frame of one type.
#[derive(Default)]
struct Fake {
    inbox: bool,
    refusing: bool,
    fails: Option<(&'static str, Unsent)>,
    inbound: Option<Inbound>,
    sent: Mutex<Vec<(String, Value)>>,
    expected: Mutex<Vec<String>>,
    /// The messages whose receipts are waited for, each with whom it was sent to.
    followed: Mutex<Vec<[String; 3]>>,
    ids: AtomicUsize,
}

impl Fake {
    fn with_inbox() -> Fake {
        Fake {
            inbox: true,
            ..Fake::default()
        }
    }

    fn sent(&self) -> Vec<Value> {
        let sent = self.sent.lock().unwrap();
        sent.iter().map(|(_, frame)| frame.clone()).collect()
    }
}

impl Peers for Fake {
    fn sessions(&self) -> Vec<PeerSession> {
        Vec::new()
    }

    fn own(&self) -> Option<Own> {
        self.inbox.then(|| Own {
            name: "alpha".into(),
            path: OWN.into(),
        })
    }

    fn inbound(&self) -> Option<Inbound> {
        self.inbound
    }

    fn send(&self, path: &str, frame: &Value) -> Result<(), Unsent> {
        if let Some((kind, why)) = &self.fails {
            if frame["type"] == *kind {
                return Err(why.clone());
            }
        }
        let sent = (path.to_owned(), frame.clone());
        self.sent.lock().unwrap().push(sent);
        Ok(())
    }

    fn expect_idle(&self, msg_id: &str, _: &str, _: &str) -> Result<(), &'static str> {
        if self.refusing {
            return Err("refused");
        }
        self.expected.lock().unwrap().push(msg_id.to_owned());
        Ok(())
    }

    fn forget_idle(&self, msg_id: &str) {
        self.expected.lock().unwrap().retain(|id| id != msg_id);
    }

    fn expect_receipt(&self, msg_id: &str, label: &str, path: &str) -> bool {
        if self.inbox {
            let message = [msg_id, label, path].map(str::to_owned);
            self.followed.lock().unwrap().push(message);
        }
        self.inbox
    }

    fn forget_receipt(&self, msg_id: &str) {
        (self.followed.lock().unwrap()).retain(|message| message[0] != msg_id);
    }

    fn message_id(&self) -> String {
        format!("id-{}", self.ids.fetch_add(1, Ordering::Relaxed))
    }
}

fn beta() -> Target {
    Target {
        label: "beta".into(),
        path: BETA.into(),
        idle_notices: true,
    }
}

fn request(message: &str, notify: bool) -> Request<'_> {
    Request {
        message,
        summary: Some("ping"),
        notify,
        child: false,
        class: Class::Bypass,
    }
}

/// The answer's JSON and the rows the person reads under the call.
fn outcome(port: &Fake, target: &Target, request: &Request) -> (Value, String) {
    let text = send(port, target, request);
    let answer: Value = serde_json::from_str(&text).unwrap();
    let rows = super::super::shown(&text).unwrap_or_default();
    (answer, rows)
}

#[test]
fn the_message_goes_first_and_then_the_subscription() {
    let port = Fake::with_inbox();
    let (answer, rows) = outcome(&port, &beta(), &request("Hello", true));
    assert_eq!(answer["success"], true);
    assert_eq!(answer["msg_id"], "id-0");
    let sent = port.sent();
    let from = format!("uds:{OWN}");
    assert_eq!(sent[0]["type"], "user");
    assert_eq!(sent[0]["from"], from);
    assert_eq!(
        sent[0]["message"]["content"],
        format!(
            "<cross-session-message from=\"{from}\" from-name=\"alpha\" from-mode=\"bypass\">\n\
             Hello\n</cross-session-message>"
        )
    );
    assert_eq!(sent[1]["action"], "notify_when_idle");
    assert_eq!(sent[1]["msg_id"], "id-1");
    assert_eq!(*port.expected.lock().unwrap(), ["id-1"]);
    assert_eq!(
        rows,
        "“ping” → sent to beta — another Ryuzi session on this machine\n\
         You will be told here when beta is next idle."
    );
}

#[test]
fn a_subscription_alone_sends_no_message() {
    let port = Fake::with_inbox();
    let (answer, rows) = outcome(&port, &beta(), &request("  ", true));
    assert_eq!(answer["success"], true);
    assert!(answer.get("msg_id").is_none());
    assert_eq!(port.sent().len(), 1);
    assert_eq!(port.sent()[0]["type"], "control");
    assert_eq!(
        rows,
        "You will be told here when beta is next idle. (another Ryuzi session on this machine)"
    );
    // Without the flag nothing is subscribed.
    let port = Fake::with_inbox();
    let (_, rows) = outcome(&port, &beta(), &request("Hello", false));
    assert_eq!(port.sent().len(), 1);
    assert!(port.expected.lock().unwrap().is_empty());
    assert_eq!(
        rows,
        "“ping” → sent to beta — another Ryuzi session on this machine"
    );
}

/// chunk-p71w9t4m.js `g` and `S`, and chunk-nkgzbsyw.js `ws`: the message still goes, with no
/// subscription, and the rows say why.
#[test]
fn no_subscription_is_made_where_no_notice_could_come() {
    let sub_agent = Request {
        child: true,
        ..request("Hello", true)
    };
    let without = Target {
        idle_notices: false,
        ..beta()
    };
    let refusing = Fake {
        refusing: true,
        ..Fake::with_inbox()
    };
    let cases: [(Fake, Target, Request, &str); 4] = [
        (
            Fake::with_inbox(),
            beta(),
            sub_agent,
            "No idle subscription was made (only the main conversation can subscribe).",
        ),
        (
            Fake::with_inbox(),
            without,
            request("Hello", true),
            "beta runs a version without idle notices; no idle subscription.",
        ),
        (
            refusing,
            beta(),
            request("Hello", true),
            "The idle subscription for beta could not be set up; you will not be told when it \
             goes idle.",
        ),
        (
            Fake::default(),
            beta(),
            request("Hello", true),
            "The idle subscription for beta could not be set up; you will not be told when it \
             goes idle.",
        ),
    ];
    for (port, target, asked, row) in cases {
        let (answer, rows) = outcome(&port, &target, &asked);
        assert_eq!(answer["success"], true, "{row}");
        assert_eq!(port.sent().len(), 1, "{row}");
        assert_eq!(port.sent()[0]["type"], "user");
        assert_eq!(rows.lines().nth(1), Some(row));
    }
    // Alone, a subscription that cannot be made does nothing.
    let port = Fake::default();
    let (answer, rows) = outcome(&port, &beta(), &request("", true));
    assert_eq!(answer["success"], false);
    assert!(rows.starts_with("The idle subscription for"), "{rows}");
}

/// chunk-nkgzbsyw.js's local-session branch, its catch, and `st`. The facts of a failed send: the
/// recipient; a Session that is gone may have exited, and ListAgents shows who is left; one that
/// is busy lives, so the same name is tried again; any other failure in its own words; and that
/// nothing was subscribed beside it.
#[test]
fn a_send_that_fails_says_why_and_a_failed_subscription_is_withdrawn() {
    let failing = |kind, why| Fake {
        fails: Some((kind, why)),
        ..Fake::with_inbox()
    };
    let cases = [
        (
            Unsent::Gone("os error 2".into()),
            ["may have just exited", "ListAgents"],
        ),
        (Unsent::Busy("os error 231".into()), ["busy", "same name"]),
        (Unsent::Other("too long".into()), ["too long", "beta"]),
    ];
    for (why, facts) in cases {
        let port = failing("user", why);
        let (answer, rows) = outcome(&port, &beta(), &request("Hello", true));
        assert_eq!(answer["success"], false);
        let message = answer["message"].as_str().unwrap();
        assert!(message.starts_with("Failed to send to beta"), "{message}");
        for fact in facts {
            assert!(message.contains(fact), "{fact}: {message}");
        }
        assert!(!message.contains("os error"), "{message}");
        assert!(message.contains("Nothing was subscribed"), "{message}");
        assert_eq!(rows, message.lines().next().unwrap());
        assert!(port.sent().is_empty() && port.expected.lock().unwrap().is_empty());
        assert!(port.followed.lock().unwrap().is_empty());
        let (answer, _) = outcome(&port, &beta(), &request("Hello", false));
        let message = answer["message"].as_str().unwrap();
        assert!(!message.contains("subscribed"), "{message}");
    }

    let port = failing("control", Unsent::Other("broken".into()));
    let (answer, _) = outcome(&port, &beta(), &request("Hello", true));
    assert_eq!(answer["success"], true);
    assert!(port.expected.lock().unwrap().is_empty());

    let port = failing("control", Unsent::Gone("os error 2".into()));
    let (answer, rows) = outcome(&port, &beta(), &request("", true));
    assert_eq!(answer["success"], false);
    assert_eq!(
        rows,
        "No session is listening at beta's address any more; no idle subscription."
    );
}

/// chunk-mpdhw2cq.js `dQi`: a Session with an inbox is told what becomes of its message, in its
/// main conversation; one without is told nothing. The facts: how the notice begins and when one
/// comes, or that nothing reports back; and that silence is no agreement.
#[test]
fn a_sent_message_says_whether_its_end_is_told_here() {
    let message = |port: &Fake, child: bool| {
        let asked = Request {
            child,
            ..request("Hello", false)
        };
        let (answer, rows) = outcome(port, &beta(), &asked);
        assert_eq!(answer["success"], true);
        assert_eq!(
            rows,
            "“ping” → sent to beta — another Ryuzi session on this machine"
        );
        answer["message"].as_str().unwrap().to_owned()
    };
    let port = Fake::with_inbox();
    let told = message(&port, false);
    let facts = [
        "[Cross-session delivery notice]",
        "holds",
        "refuses",
        "drops",
        "not yet read",
        "silence as agreement",
    ];
    for fact in facts {
        assert!(told.contains(fact), "{fact}: {told}");
    }
    assert!(!told.contains("nothing reports back"), "{told}");
    let followed = [["id-0", "beta", BETA].map(str::to_owned)];
    assert_eq!(*port.followed.lock().unwrap(), followed);
    assert!(message(&port, true).contains("a reply or such a notice comes to this session's main"));

    let port = Fake::default();
    let untold = message(&port, false);
    assert!(untold.contains("nothing reports back"), "{untold}");
    assert!(untold.contains("silence as agreement"), "{untold}");
    assert!(!untold.contains("delivery notice"), "{untold}");
    assert!(message(&port, true).contains("a reply comes to this session's main conversation"));
}

/// chunk-p71w9t4m.js `_`: who is told of the notice follows this Session's `crossSessionInbound`.
/// The facts: `hold` shows it to the user only; without a value the sender's permission class
/// decides; `accept` always tells the Model.
#[test]
fn a_subscription_says_who_will_read_the_notice() {
    let told = |inbound| {
        let port = Fake {
            inbound,
            ..Fake::with_inbox()
        };
        let (answer, rows) = outcome(&port, &beta(), &request("", true));
        assert!(
            rows.starts_with("You will be told here when beta is next idle."),
            "{rows}"
        );
        answer["message"].as_str().unwrap().to_owned()
    };
    let held = told(Some(Inbound::Hold));
    assert!(held.contains("crossSessionInbound"), "{held}");
    assert!(held.contains("not you"), "{held}");
    let unset = told(None);
    assert!(unset.contains("permission class"), "{unset}");
    let accepted = told(Some(Inbound::Accept));
    assert!(!accepted.contains("your user"), "{accepted}");
}

#[test]
fn a_message_is_not_sent_to_this_session() {
    let port = Fake::with_inbox();
    let own = Target {
        path: OWN.into(),
        ..beta()
    };
    let (answer, rows) = outcome(&port, &own, &request("Hello", true));
    assert_eq!(answer["success"], false);
    assert!(port.sent().is_empty());
    assert!(
        rows.starts_with("Not sent — that address is this session"),
        "{rows}"
    );
}

fn listed(name: &str, path: &str) -> PeerSession {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    PeerSession {
        name: name.into(),
        reference: reference(path),
        path: path.into(),
        kind: Some("interactive".into()),
        status: Some("idle".into()),
        cwd: r"C:\work".into(),
        started_ms: now - 5_000,
        idle_notices: true,
    }
}

/// A reply's `uds:` address is taken as it is; a name is looked up among the peers; an ambiguous
/// one says who could be meant, and the row says it in the person's words.
#[test]
fn a_recipient_is_an_address_or_a_peer_name() {
    let peers = [
        listed("alpha", "p1"),
        listed("twin", "p2"),
        listed("twin", "p3"),
    ];
    let found = target(&peers, &format!("uds:{BETA}"))
        .unwrap()
        .ok()
        .unwrap();
    assert_eq!(
        (found.label, found.path),
        (format!("uds:{BETA}"), BETA.into())
    );
    let found = target(&peers, "alpha").unwrap().ok().unwrap();
    assert_eq!((found.label.as_str(), found.path.as_str()), ("alpha", "p1"));
    assert!(target(&peers, "nobody").is_none());
    let row = |to: &str| {
        let message = target(&peers, to).unwrap().err().unwrap();
        super::super::shown(&failed(&message)).unwrap()
    };
    let twins = "('twin' on this machine, 'twin' on this machine); asked Ryuzi to pick one.";
    assert_eq!(
        row("twin"),
        format!("Not sent — 2 agents are named 'twin' {twins}")
    );
    assert_eq!(
        row("twi"),
        format!("Not sent — 'twi' matches 2 agents by prefix {twins}")
    );
    assert_eq!(
        row("alp"),
        "Not sent — no agent is named 'alp' exactly; asked Ryuzi to confirm it means 'alpha'."
    );
    let confirm = target(&peers, "alp").unwrap().err().unwrap();
    let chosen = format!("alpha [{}]", reference("p1"));
    assert!(
        confirm.ends_with(&format!("e.g. {{\"to\": \"{chosen}\", ...}}")),
        "{confirm}"
    );
    let four: Vec<PeerSession> = ["a", "b", "c", "d"].map(|path| listed("x", path)).into();
    let more = target(&four, "x").unwrap().err().unwrap();
    assert!(
        more.contains("\n  …and 1 more — use ListAgents to see them all."),
        "{more}"
    );
    assert!(shown(&more).unwrap().contains("on this machine, …)"));
}

/// chunk-wyfs82a7.js `be` and `Le`: a peer's row in ListAgents and in /list-agents.
#[test]
fn a_listing_names_each_peer_with_its_state_and_age() {
    let peers = [listed("beta", BETA)];
    assert_eq!(
        tool_section(&peers),
        format!(
            "Peer sessions (1):\n  beta [{}]  ·  interactive  ·  idle  ·  started 5s ago",
            reference(BETA)
        )
    );
    assert_eq!(
        command_section(&peers),
        "Other Ryuzi sessions (1):\n  [idle]  ·  beta  ·  C:\\work  ·  started 5s ago"
    );
    for (cwd, shown) in [("", "(unknown directory)"), ("?", "?")] {
        let unknown = PeerSession {
            status: None,
            cwd: cwd.into(),
            ..listed("beta", BETA)
        };
        assert_eq!(
            command_section(&[unknown]),
            format!(
                "Other Ryuzi sessions (1):\n  [unknown]  ·  beta  ·  {shown}  ·  started 5s ago"
            )
        );
    }
}
