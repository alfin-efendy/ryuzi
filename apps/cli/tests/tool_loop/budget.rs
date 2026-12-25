//! `--max-budget-usd` over the requests a Turn sends besides the conversation's: a foreground
//! sub-agent's, and the WebFetch helper's, priced by the user's `modelPricing`. Each reply of the
//! mock costs $0.000148 at the prices below: 12 input tokens at $4/M and 5 output tokens at
//! $20/M. These pin print mode's results for the Turn driver's budget (engine-session-and-turn
//! ticket 40).
use super::*;

/// The user's prices of the main Model.
const PRICED: &str = r#"{"modelPricing":{"anthropic::claude-opus-5-5":{"inputUsdPerMillion":4,"outputUsdPerMillion":20}}}"#;

/// A budget one reply leaves room under and two exhaust.
const BUDGET: &str = "0.0002";

fn priced(mut setup: Setup) -> Setup {
    setup.settings.push(("user", PRICED.to_owned()));
    setup
}

/// [`priced`], without and with the switch under which a foreground sub-agent runs on a thread of
/// its own, from where it may go on in the background (F12 R34): the budget holds in both.
fn within_and_beside() -> [Setup; 2] {
    let auto = ("RYUZI_AUTO_BACKGROUND_TASKS", "1".to_owned());
    [vec![], vec![auto]].map(|env| {
        priced(Setup {
            env,
            ..Setup::default()
        })
    })
}

/// The Agent call of a foreground sub-agent.
fn agent_call() -> String {
    let input = json!({"description": "Check", "prompt": "Check the marker.",
        "run_in_background": false, "subagent_type": "general-purpose"});
    tool_use_script("msg_agent", "toolu_agent", "Agent", &input.to_string())
}

/// A foreground sub-agent's reply costs more than the budget left: print mode charges it, the
/// sub-agent fails, and the Turn ends before another conversation request, with the budget's
/// error. The main reply and the sub-agent's are the only requests.
#[test]
fn print_budget_charges_a_foreground_sub_agents_reply() {
    for setup in within_and_beside() {
        // Its reply asks for a call, which would take a second one.
        let looks = tool_use_script("msg_child", "toolu_look", "Glob", r#"{"pattern":"*.md"}"#);
        let run = ToolRun::new(
            &["-p", "Run the sub-agent.", "--max-budget-usd", BUDGET],
            &setup,
            |_| vec![agent_call(), looks.clone()],
        );
        assert_eq!(run.bodies().len(), 2, "{:?}: {}", setup.env, run.stderr());
        assert_eq!(run.code(), Some(1));
        assert_eq!(run.stdout(), "Error: Exceeded USD budget (0.0002)");
        assert_eq!(run.stderr(), "");
    }
}

/// A sub-agent within a foreground one reaches the budget: neither goes on, nor does the Turn.
#[test]
fn print_budget_ends_with_a_nested_sub_agent_that_reaches_it() {
    for setup in within_and_beside() {
        let below = agent_call().replace("toolu_agent", "toolu_below");
        let run = ToolRun::new(
            &["-p", "Run the sub-agent.", "--max-budget-usd", "0.0004"],
            &setup,
            |_| vec![agent_call(), below.clone()],
        );
        assert_eq!(run.bodies().len(), 3, "{:?}: {}", setup.env, run.stderr());
        assert_eq!(run.code(), Some(1));
        assert_eq!(run.stdout(), "Error: Exceeded USD budget (0.0004)");
        assert_eq!(run.stderr(), "");
    }
}

/// A foreground sub-agent on a Model without a price: its reply's cost is not known, so the
/// budget cannot hold any more, and the Turn ends as when it is reached.
#[test]
fn print_budget_ends_with_a_sub_agent_of_unknown_cost() {
    for setup in within_and_beside() {
        let input = json!({"description": "Check", "prompt": "Check the marker.",
            "run_in_background": false, "model": "haiku"});
        let call = tool_use_script("msg_agent", "toolu_agent", "Agent", &input.to_string());
        let looks = tool_use_script("msg_child", "toolu_look", "Glob", r#"{"pattern":"*.md"}"#);
        let run = ToolRun::new(
            &["-p", "Run the sub-agent.", "--max-budget-usd", "0.01"],
            &setup,
            |_| vec![call.clone(), looks.clone()],
        );
        assert_eq!(run.bodies().len(), 2, "{:?}: {}", setup.env, run.stderr());
        assert_eq!(run.code(), Some(1));
        assert_eq!(run.stdout(), "Error: Exceeded USD budget (0.01)");
        assert_eq!(run.stderr(), "");
    }
}

/// The same Turn with json output: the budget result, the cost of both replies.
#[test]
fn print_budget_charges_a_foreground_sub_agents_reply_in_its_result() {
    let mut argv = vec!["-p", "Run the sub-agent.", "--max-budget-usd", BUDGET];
    argv.extend(["--output-format", "json"]);
    for setup in within_and_beside() {
        let run = ToolRun::new(&argv, &setup, |_| vec![agent_call()]);
        assert_eq!(run.bodies().len(), 2, "{:?}: {}", setup.env, run.stderr());
        assert_eq!(run.code(), Some(1));
        let result = run.result();
        assert_eq!(result["subtype"].str(), "error_max_budget_usd");
        assert_eq!(result["total_cost_usd"].to_text(), "0.000296");
    }
}

/// A sub-agent's reply with no visible output would be followed up without a usage checkpoint:
/// print mode stops the follow-up by interrupting the Turn, which ends as an interrupted one
/// does, with nothing more sent.
#[test]
fn print_budget_refuses_a_sub_agents_automatic_follow_up() {
    for mut setup in within_and_beside() {
        setup.mock = vec!["--respond", "reply:Unused.", "--respond", "reply:"];
        let run = ToolRun::new(
            &["-p", "Run the sub-agent.", "--max-budget-usd", "0.01"],
            &setup,
            |_| vec![agent_call()],
        );
        assert_eq!(run.bodies().len(), 2, "{:?}: {}", setup.env, run.stderr());
        assert_eq!(run.code(), Some(0));
        assert_eq!(run.stdout(), "Execution error");
        assert_eq!(run.stderr(), "");
    }
}

/// The WebFetch call of `url`.
fn fetch_call(url: &str) -> String {
    webfetch_script("toolu_fetch", url, "Read it.")
}

/// A WebFetch helper's reply costs more than the budget left: print mode charges it, the call
/// still answers, and the Turn ends before another conversation request with the budget's
/// error.
#[test]
fn print_budget_charges_the_web_fetch_helpers_reply() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/page.txt");
    let mut setup = priced(fetch_setup(&receiver.cert));
    setup.trusted = true;
    let server = receiver.receive(
        |_, stream| {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nheron")
                .unwrap();
        },
        1,
    );
    let argv = [
        "-p",
        "Fetch the page.",
        "--max-budget-usd",
        BUDGET,
        "--allowedTools",
        "WebFetch",
    ];
    let run = ToolRun::new(&argv, &setup, |_| vec![fetch_call(&url)]);
    server.join().unwrap();
    assert_eq!(run.bodies().len(), 2, "{}", run.stderr());
    assert_eq!(run.code(), Some(1));
    assert_eq!(run.stdout(), "Error: Exceeded USD budget (0.0002)");
}

/// A WebFetch helper Model without verified pricing: the helper is refused before anything goes
/// to it, so the call fails as a helper that could not answer, and the Turn goes on.
#[test]
fn print_budget_refuses_an_unpriced_web_fetch_helper() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/page.txt");
    let mut setup = priced(fetch_setup(&receiver.cert));
    setup.trusted = true;
    setup
        .env
        .push(("ANTHROPIC_SMALL_FAST_MODEL", "helper-unpriced".into()));
    let server = receiver.receive(
        |_, stream| {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nheron")
                .unwrap();
        },
        1,
    );
    let argv = [
        "-p",
        "Fetch the page.",
        "--max-budget-usd",
        "0.01",
        "--output-format",
        "json",
        "--allowedTools",
        "WebFetch",
    ];
    let run = ToolRun::new(&argv, &setup, |_| vec![fetch_call(&url)]);
    server.join().unwrap();
    let bodies = run.bodies();
    assert!(
        bodies.iter().all(|body| body["model"].str() == MODEL),
        "{}",
        run.stderr()
    );
    assert_eq!(bodies.len(), 2);
    assert!(run.output.status.success());
    let result = &run.tool_results(1)[0];
    assert_eq!(
        result["content"].str(),
        "The helper Model could not summarize the page."
    );
    assert_eq!(result["is_error"], Json::Bool(true));
    assert_eq!(run.result()["total_cost_usd"].to_text(), "0.000296");
}
