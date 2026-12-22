//! AS6 on conhost, Free first (ADR 0080) with at most one isolated Go replay
//! (ADR 0084). Only an explicit --ignored run contacts the service.

#![cfg(windows)]

mod common;
#[path = "terminal_live/offline.rs"]
mod offline;

use common::shell::{
    checkpoint, exit_by_ctrl_c_twice, keys, quick, row, text, tree, wait_for, wait_for_within,
    Capture, Control, Probe, Step, PRODUCT, VERSION,
};
use ryuzi_engine::adapters::output::catalog::{self, go, terminal};
use serde_json::Value;

const SIZE: (usize, usize) = (120, 40);
const PROMPT: &str = "Reply with one line.";
const KEY_NAME: &str = "RYUZI_LIVE_OPENCODE_GO_KEY";
const CHAT: &[(&str, &str)] = &[(PROMPT, "chat")];
const MESSAGES: &[(&str, &str)] = &[(PROMPT, "messages")];
const SWITCH: &[(&str, &str)] = &[
    ("Reply in one short sentence about a pebble.", "messages"),
    ("Reply in one short sentence about a leaf.", "messages"),
    ("Reply in one short sentence about a cloud.", "chat"),
];

#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn a_prompt_streams_from_opencode_free_at_120x40() {
    live(MESSAGES);
}

#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn an_openai_prompt_streams_from_opencode_free_at_120x40() {
    live(CHAT);
}

#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn p11_three_live_prompts_switch_providers_after_consent() {
    live(SWITCH);
}

type Turns<'a> = &'a [(&'a str, &'a str)];

fn live(turns: Turns<'_>) {
    // The offline terminal gate includes ignored tests. Exercise these exact
    // scenarios on loopback there, without consulting the owner's environment.
    if !std::env::args().any(|arg| arg == "--ignored") {
        offline::free_only(turns);
        return;
    }
    std::env::set_var("NO_PROXY", "127.0.0.1,localhost,opencode.ai");
    let profiles = [std::sync::OnceLock::new(), std::sync::OnceLock::new()];
    scenario(
        turns,
        None,
        || std::env::var(KEY_NAME).ok(),
        &mut |line| eprintln!("{line}"),
        |paid| profiles[paid as usize].get_or_init(Probe::new),
    )
    .unwrap_or_else(|why| panic!("{why}"));
}

fn go_pick<'a>(
    models: &'a [go::Model],
    requested: &str,
    exclude: Option<&str>,
) -> Result<(&'a go::Model, &'static str), String> {
    fn small(model: &go::Model) -> bool {
        model
            .family
            .as_deref()
            .is_some_and(|family| family.eq_ignore_ascii_case("gpt-luna"))
            || model.family.iter().chain([&model.id]).any(|name| {
                name.split(|ch: char| !ch.is_ascii_alphanumeric())
                    .any(|token| {
                        matches!(
                            token.to_ascii_lowercase().as_str(),
                            "flash" | "mini" | "lite" | "haiku" | "small"
                        )
                    })
            })
    }
    // min_by keeps the first catalog row on a tie. Only the selected API counts.
    models
        .iter()
        .filter(|m| Some(m.id.as_str()) != exclude)
        .filter_map(|m| {
            let wire = match m.api {
                go::Api::Messages => "messages",
                go::Api::ChatCompletions => "chat",
                go::Api::Responses => "responses",
                go::Api::GenerateContent => "generate-content",
            };
            // Paid proof needs a paid Model (ADR 0084); the Go list also carries free ones.
            let price = Some(m.input_price? + m.output_price?).filter(|p| *p > 0.0)?;
            Some(((wire != requested, !small(m)), price, m, wire))
        })
        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))
        .map(|(_, _, model, wire)| (model, wire))
        .ok_or_else(|| {
            if exclude.is_some() {
                "OpenCode Go needs two distinct priced Models".into()
            } else {
                "OpenCode Go has no priced Model".into()
            }
        })
}

struct Plan {
    provider: &'static str,
    models: Vec<(String, String)>,
    listing: String,
}

// The switch is planned up front so a one-Model catalog cannot start a
// partial paid run. Reuse the exact first selection for the second Turn.
fn selections(
    turns: Turns<'_>,
    mut pick: impl FnMut(&str, Option<&str>) -> Result<(String, String), String>,
) -> Result<Vec<(String, String)>, String> {
    let first = pick(turns[0].1, None)?;
    if let Some((_, requested)) = turns.get(2) {
        let next = pick(requested, Some(&first.0))?;
        Ok(vec![first.clone(), first, next])
    } else {
        Ok(vec![first])
    }
}

impl Plan {
    fn free(port: Option<u16>, turns: Turns<'_>) -> Result<Self, String> {
        let rows =
            terminal::free_models(port).map_err(|why| format!("OpenCode Free catalog: {why}"))?;
        let models = selections(turns, |requested, exclude| {
            let mut choices = rows.iter().filter(|(id, _)| Some(id.as_str()) != exclude);
            choices
                .clone()
                .find(|(_, wire)| wire == requested)
                .or_else(|| choices.next())
                .cloned()
                .ok_or_else(|| {
                    if exclude.is_none() {
                        "OpenCode Free catalog has no eligible Models".into()
                    } else {
                        "OpenCode Free needs two distinct Models".into()
                    }
                })
        })?;
        Ok(Self {
            provider: "opencode-free",
            listing: serde_json::to_string(&models).unwrap(),
            models,
        })
    }

    fn go(port: Option<u16>, turns: Turns<'_>) -> Result<Self, String> {
        let effort = catalog::Effort::default();
        if let Some(port) = port {
            effort.go_loopback(port);
        }
        let rows = effort.discover_go(&Default::default())?;
        let mut listing = Vec::new();
        let models = selections(turns, |requested, exclude| {
            let (row, wire) = go_pick(&rows, requested, exclude)?;
            listing.push(terminal::go_row(row));
            Ok((row.id.clone(), wire.into()))
        })?;
        Ok(Self {
            provider: "opencode-go",
            models,
            listing: Value::Array(listing).to_string(),
        })
    }

    fn selector(&self, index: usize) -> String {
        format!("{}::{}", self.provider, self.models[index].0)
    }
}

struct Refusal {
    status: Option<u64>,
    code: Option<String>,
    message: String,
}

impl Refusal {
    fn free_limit(&self) -> bool {
        self.status == Some(429) && self.code.as_deref() == Some("FreeUsageLimitError")
    }
}

fn scenario<'a>(
    turns: Turns<'_>,
    port: Option<u16>,
    key: impl FnOnce() -> Option<String>,
    report: &mut impl FnMut(&str),
    probe: impl Fn(bool) -> &'a Probe,
) -> Result<(), String> {
    let free = Plan::free(port, turns)?;
    let refusal = match run(probe(false), turns, port, &free, None, report) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    report(&refusal.message);
    if !refusal.free_limit() {
        return Err(refusal.message);
    }
    let Some(key) = key().filter(|k| !k.trim().is_empty()) else {
        return Err(format!(
            "{} No nonblank {KEY_NAME} for replay.",
            refusal.message
        ));
    };
    let result = Plan::go(port, turns).and_then(|go| {
        run(probe(true), turns, port, &go, Some(&key), report).map_err(|failure| failure.message)
    });
    result.map_err(|why| {
        let both = format!("{} Go replay failed: {why}", refusal.message);
        report(&both);
        both
    })
}

// The shell records status and normalized errorType only on the final Turn
// failure. Retry entries and the rendered message never authorize a replay.
fn journal(probe: &Probe) -> Vec<Value> {
    let projects = probe.profile.join("projects");
    let journals: Vec<_> = tree(&projects)
        .into_iter()
        .filter(|entry| entry.ends_with(".jsonl"))
        .collect();
    assert_eq!(journals.len(), 1, "{journals:?}");
    std::fs::read_to_string(projects.join(&journals[0]))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn run(
    probe: &Probe,
    turns: Turns<'_>,
    port: Option<u16>,
    plan: &Plan,
    key: Option<&str>,
    report: &mut impl FnMut(&str),
) -> Result<(), Refusal> {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps: Vec<Step> = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for (i, &(prompt, _)) in turns.iter().enumerate() {
        let model = &plan.models[i].0;
        if i > 0 && model != &plan.models[i - 1].0 {
            steps.extend([
                text("switch", &format!("/model {}", plan.selector(i))),
                keys("select", &["Enter"]),
                wait_for("selected", &format!("Set model to {model}")),
            ]);
        }
        let done = wait_for_within(&format!("done-{i}"), "? for shortcuts", 120_000);
        steps.extend([
            text(&format!("prompt-{i}"), prompt),
            quick(keys(&format!("send-{i}"), &["Enter"])),
            wait_for(&format!("busy-{i}"), "esc to interrupt"),
            if i + 1 < turns.len() {
                checkpoint(done)
            } else {
                done
            },
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());

    let mut extra = vec![
        ("ANTHROPIC_API_KEY", String::new()),
        (
            if key.is_some() {
                "RYUZI_TEST_GO_MODELS"
            } else {
                "RYUZI_TEST_FREE_MODELS"
            },
            plan.listing.clone(),
        ),
    ];
    if let Some(port) = port {
        extra.push(("RYUZI_TEST_FREE_PORT", port.to_string()));
        extra.push(("RYUZI_TEST_GO_PORT", port.to_string()));
    } else {
        extra.push(("NO_PROXY", "127.0.0.1,localhost,opencode.ai".into()));
    }
    let mut sent = 0;
    let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut observe = |record: &common::json::Json| {
            let label = record["label"].str();
            if label.starts_with("send-") {
                let requested = turns[sent].1;
                let wire = &plan.models[sent].1;
                let missing = if requested != wire {
                    format!(" missing {requested}")
                } else {
                    String::new()
                };
                report(&format!(
                    "Turn {} {} ({wire}){missing}",
                    sent + 1,
                    plan.selector(sent)
                ));
                sent += 1;
            }
            record["action"].get("onStop").is_none()
                || record["outcome"].get("matched") == Some(&common::json::Json::Bool(false))
                || !journal(probe).iter().any(|v| v["type"] == "turn-error")
        };
        let control = Control {
            inherit: key.map(|value| (KEY_NAME, value)),
            proceed: &mut observe,
        };
        let capture = probe.launch_controlled(
            &["--model", &plan.selector(0)],
            &workspace,
            SIZE,
            &steps,
            &extra,
            control,
        );
        assert_eq!(capture.exit_code(), 0);
        probe.assert_no_provider_request();
        let records = journal(probe);
        let prompts: Vec<_> = records
            .iter()
            .filter(|r| r["type"] == "user" && r.get("model").is_some())
            .collect();
        let refusal = records.iter().find(|v| v["type"] == "turn-error");
        assert_eq!(prompts.len(), sent);
        assert!(sent > 0 && (sent == turns.len() || refusal.is_some()));
        for (i, record) in prompts.iter().enumerate() {
            assert_eq!(record["message"]["content"], turns[i].0);
            assert_eq!(record["model"], plan.selector(i));
            if i + 1 == sent {
                if let Some(error) = refusal {
                    return Err(Refusal {
                        status: error["status"].as_u64(),
                        code: error["errorType"].as_str().map(str::to_owned),
                        message: format!(
                            "{} Turn {}: {}",
                            plan.selector(i),
                            i + 1,
                            error["text"].as_str().unwrap_or("request failed")
                        ),
                    });
                }
            }
            let reply = assert_reply_for(&capture, &format!("done-{i}"), turns[i].0);
            if port.is_some() {
                assert_eq!(
                    reply,
                    if key.is_some() {
                        "Go reply"
                    } else {
                        "Free reply"
                    }
                );
            }
        }
        Ok(())
    }));
    checked.unwrap_or_else(|_| {
        Err(Refusal {
            status: None,
            code: None,
            message: format!("{} terminal or Session check failed", plan.provider),
        })
    })
}

fn assert_reply_for(capture: &Capture, label: &str, prompt: &str) -> String {
    let screen = capture.screen(label);
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
    let prompt = rows
        .iter()
        .position(|text| text.ends_with(prompt))
        .unwrap_or_else(|| panic!("no prompt row: {rows:#?}"));
    let reply = rows[prompt..]
        .iter()
        .position(|text| {
            text.strip_prefix("● ")
                .is_some_and(|text| !text.trim().is_empty())
        })
        .map(|offset| prompt + offset)
        .unwrap_or_else(|| panic!("no reply row with text: {rows:#?}"));
    assert!(
        rows[reply + 1..]
            .iter()
            .any(|text| text.starts_with("✻ Worked for ")),
        "no completion row under the reply: {rows:#?}"
    );
    assert!(
        rows.iter().all(|text| !text.contains("API Error")),
        "{rows:#?}"
    );
    rows[reply].strip_prefix("● ").unwrap().trim().to_owned()
}
