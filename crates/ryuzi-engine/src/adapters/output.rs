//! Adapters that read and write state outside the process, and carry requests to Providers: the
//! profile and project files, the instruction files, the global git ignore file, the prompt
//! history, the Session journal, the repository a Workspace is in and what git says about it, the
//! plugins and marketplaces on disk, the custom theme files, the temporary directory, the
//! clipboard's image and text, the codec that fits a picture to the limits, other processes, the
//! background service of a profile, the Anthropic Messages and OpenAI Chat Completions APIs, the
//! shell, files and searches Actions use, and the engine that runs workflow scripts.

pub mod agents;
pub mod anthropic;
pub mod antigravity;
pub mod assembly;
pub mod catalog;
pub mod clipboard;
pub mod commands;
pub mod credentials;
pub mod daemon;
mod digest;
pub mod enrollment;
mod exa;
pub mod files;
mod front_matter;
pub mod git;
pub mod git_ignore;
pub mod history;
pub mod hooks;
mod http;
pub mod instructions;
pub mod journal;
pub mod loopback;
pub mod mcp;
pub mod openai;
pub mod opencode;
pub mod opener;
pub mod patterns;
pub mod peers;
pub mod picture;
pub mod plan;
pub mod plugins;
pub mod process;
pub mod profile;
pub mod quota;
#[cfg(any(test, feature = "testing"))]
pub mod recording;
pub mod repository;
pub mod safe_mode;
mod saved_accounts;
mod search;
pub mod settings;
mod sse;
pub mod team_files;
pub mod temporary;
pub mod themes;
pub mod tools;
mod web_fetch;
pub mod workflow;
pub mod workflows;

/// User content for Providers that take a single text prompt, including reminders
/// only at the first prompt. The literal slash invocation stays in the transcript.
fn plain_prompt(
    text: &str,
    body: Option<&str>,
    first: &mut bool,
    reminders: &[String],
) -> (bool, String) {
    let first = std::mem::take(first);
    let prompt = match body {
        Some(body) => format!("{text}\n{body}"),
        None => text.to_owned(),
    };
    let text = if first && !reminders.is_empty() {
        format!("{}\n\n{prompt}", reminders.join("\n\n"))
    } else {
        prompt
    };
    (first, text)
}

#[cfg(test)]
mod combo_tests {
    use super::*;
    use crate::application::chat::{Chat, Credential, Delta};
    use crate::application::combo::parse_combos;
    use crate::application::retry::Interrupt;
    use crate::domain::turn::{failure, TurnError};
    use serde_json::json;

    fn error(provider: &str, status: u16, body: &str) -> TurnError {
        let response = || http::Response::scripted(status, body);
        let key = Credential::api_key("synthetic-key");
        match provider {
            "anthropic" => anthropic::answered(status, |_| None, body, None, None),
            "openai" => openai::answered(response(), None, "api.openai.com".into(), &key, None),
            "codex" => openai::responses::answered(
                response(),
                None,
                openai::responses::Access::Codex(&key, None),
                "fixture-model",
            ),
            "antigravity" => antigravity::answered(response(), None, key.secret()),
            "opencode-free" => opencode::free_answer(response(), None),
            _ => unreachable!(),
        }
    }

    #[test]
    fn api_key_authentication_stops_immediately_only_in_a_combo() {
        use crate::application::chat::{Provider, Request};
        for provider in ["anthropic", "openai"] {
            for combo in [true, false] {
                let mut replies = vec![(
                    "401 Unauthorized",
                    "application/json",
                    r#"{"error":{"type":"authentication_error","message":"Invalid key"}}"#
                        .to_owned(),
                )];
                if !combo {
                    replies.push((
                        "403 Forbidden",
                        "application/json",
                        r#"{"error":{"message":"Permission denied"}}"#.to_owned(),
                    ));
                }
                let (endpoint, worker) = catalog::tests::serve(replies);
                let var = |name: &str| {
                    name.ends_with("_BASE_URL")
                        .then(|| format!("http://{}", endpoint.host_header()))
                };
                let adapter: Box<dyn Provider> = if provider == "anthropic" {
                    Box::new(anthropic::Anthropic::new(var))
                } else {
                    Box::new(openai::OpenAi::new(var))
                };
                let mut key = Credential::api_key("synthetic-key");
                key.combo = combo;
                let request = Request {
                    model: "one".into(),
                    messages: vec![crate::domain::session::Message::User("prompt".into())],
                    tools: Vec::new(),
                    context: Default::default(),
                };
                let stop = Interrupt::default();
                let result = adapter.stream(
                    &request,
                    &key,
                    &mut |part| {
                        if combo && matches!(part, Delta::Retry(_)) {
                            stop.set();
                        }
                    },
                    &mut |_| {},
                    &stop,
                );
                let expected = if combo { 401 } else { 403 };
                assert!(
                    matches!(result, Err(TurnError::Answered(a)) if a.account_refused == combo && a.status == expected)
                );
                assert_eq!(worker.join().unwrap().len(), if combo { 1 } else { 2 });
            }
        }
    }

    #[test]
    fn scripted_failures_only_move_on_for_structured_refusals() {
        for provider in [
            "anthropic",
            "openai",
            "codex",
            "antigravity",
            "opencode-free",
        ] {
            let auth = if provider == "antigravity" {
                r#"{"error":{"status":"UNAUTHENTICATED"}}"#
            } else {
                r#"{"error":{"type":"authentication_error"}}"#
            };
            for (status, body, moves) in [
                (401, auth, provider != "opencode-free"),
                (
                    401,
                    r#"{"error":{"type":"token_revoked"}}"#,
                    matches!(provider, "openai" | "anthropic" | "codex"),
                ),
                (
                    403,
                    r#"{"error":{"code":"session_revoked"}}"#,
                    matches!(provider, "openai" | "codex"),
                ),
                (
                    403,
                    r#"{"error":{"message":"session has been revoked"}}"#,
                    false,
                ),
                (403, r#"{"error":{"message":"Permission denied"}}"#, false),
                (404, r#"{"error":{"code":"model_not_found"}}"#, false),
                (
                    403,
                    r#"{"detail":{"code":"invalid_workspace_selected"}}"#,
                    false,
                ),
                // A typed denial of the ChatGPT subscription refuses no account, whatever
                // stands beside its code.
                (
                    403,
                    r#"{"error":{"type":"session_revoked","code":"codex_workspace_access_denied"}}"#,
                    matches!(provider, "openai" | "anthropic"),
                ),
                (
                    400,
                    r#"{"error":{"type":"token_revoked","code":"model_not_found"}}"#,
                    matches!(provider, "openai" | "anthropic"),
                ),
                (
                    400,
                    r#"{"error":{"type":"invalid_request_error","message":"token was revoked"}}"#,
                    false,
                ),
                (401, "token has been revoked", false),
                (
                    403,
                    r#"{"error":{"details":[{"domain":"cloudcode-pa.googleapis.com","reason":"VALIDATION_REQUIRED"}]}}"#,
                    provider == "antigravity",
                ),
                (
                    403,
                    r#"{"error":{"details":[{"domain":"cloudcode-pa.googleapis.com","reason":"TOS_VIOLATION"}]}}"#,
                    false,
                ),
                (0, "", false),
            ] {
                let failure = if status == 0 {
                    http::unreached(http::Failure::Connect(
                        std::io::ErrorKind::ConnectionRefused.into(),
                    ))
                } else {
                    error(provider, status, body)
                };
                let (first, gate) =
                    recording::Recording::new("openai", "OpenAI", &["one"], Some("one"))
                        .scripted(vec![], Some(failure));
                drop(gate);
                let second =
                    recording::Recording::new("anthropic", "Anthropic", &["two"], Some("two"))
                        .shared();
                let mut chat = Chat::new(
                    vec![first.shared(), second.clone()],
                    Box::new(credentials::Memory::default()),
                );
                let settings = json!({"combos":{"team":{"strategy":"priority","targets":[
                    {"provider":"openai","account":"a","model":"one"},
                    {"provider":"anthropic","account":"b","model":"two"}
                ]}}});
                chat.select_combo(
                    parse_combos(&settings).unwrap().remove("team").unwrap(),
                    vec![Credential::api_key("a"), Credential::api_key("b")],
                )
                .unwrap();
                let mut notices = 0;
                let result = chat.submit("prompt").unwrap().run(
                    &mut |part| {
                        if matches!(part, Delta::AccountRefused(_)) {
                            notices += 1;
                        }
                    },
                    &Interrupt::default(),
                );
                assert_eq!(result.is_ok(), moves, "{provider} {status} {body}");
                assert_eq!(second.requests().len(), usize::from(moves));
                assert_eq!(notices, usize::from(moves));
            }
        }
    }

    #[test]
    fn pinned_tool_refusal_stays_with_responder() {
        use crate::domain::action::{Content, ToolResult, ToolUse};
        use crate::domain::session::Message;
        let call = Content::ToolUse(ToolUse {
            id: "c".into(),
            name: "Read".into(),
            input: Default::default(),
        });
        let failure = error(
            "openai",
            401,
            r#"{"error":{"type":"authentication_error"}}"#,
        );
        let (first, gate) = recording::Recording::new("openai", "OpenAI", &["one"], Some("one"))
            .turns(vec![vec![call]])
            .scripted(vec![], Some(failure));
        drop(gate);
        let first = first.shared();
        let second =
            recording::Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
        let mut chat = Chat::new(
            vec![first.clone(), second.clone()],
            Box::new(credentials::Memory::default()),
        );
        let settings = json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","account":"a","model":"one"},
            {"provider":"anthropic","account":"b","model":"two"}
        ]}}});
        chat.select_combo(
            parse_combos(&settings).unwrap().remove("team").unwrap(),
            vec![Credential::api_key("a"), Credential::api_key("b")],
        )
        .unwrap();
        let outgoing = chat.submit("first").unwrap();
        let stop = Interrupt::default();
        let reply = outgoing.run(&mut |_| {}, &stop).unwrap();
        let mut messages = outgoing.messages().to_vec();
        messages.push(Message::AssistantBlocks(reply.content));
        messages.push(Message::UserBlocks(vec![Content::ToolResult(
            ToolResult::ran("c", "result", None),
        )]));
        let result = outgoing.continue_with(
            &messages,
            &mut |d| assert!(!matches!(d, Delta::AccountRefused(_))),
            &mut |_| {},
            &stop,
        );
        assert!(matches!(result, Err(TurnError::Answered(a)) if a.account_refused));
        assert_eq!(first.keys(), ["a", "a"]);
        assert!(second.requests().is_empty());
    }

    fn plain_errors(provider: &str) {
        let generic = error(
            provider,
            403,
            r#"{"error":{"message":"Permission denied"}}"#,
        );
        assert_eq!(
            failure::reason(&generic),
            "API Error: 403 Permission denied"
        );
        let mut sends = 0;
        let result = credentials::send_authorized::<()>(
            false,
            |rejected| {
                if rejected.is_some() {
                    return Err(enrollment::exchange_error(
                        401,
                        &json!({"error":"invalid_grant"}),
                        true,
                    ));
                }
                Ok((Credential::api_key("synthetic-key"), false))
            },
            |_, _, _| {
                sends += 1;
                Err(error(provider, 401, r#"{"error":{"message":"Expired"}}"#))
            },
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        );
        assert_eq!(sends, 1);
        assert_eq!(
            failure::reason(&result.unwrap_err()),
            "Subscription authorization failed (HTTP 401): invalid_grant."
        );
    }

    #[test]
    fn plain_anthropic_errors() {
        plain_errors("anthropic");
    }

    #[test]
    fn plain_openai_errors() {
        plain_errors("codex");
        let generic = error(
            "openai",
            403,
            r#"{"error":{"message":"Permission denied"}}"#,
        );
        assert_eq!(
            failure::reason(&generic),
            "API Error: 403 Permission denied"
        );
    }

    #[test]
    fn a_denied_workspace_is_told_in_the_frame_on_the_subscription_path_alone() {
        let body = r#"{"detail":{"code":"invalid_workspace_selected"}}"#;
        assert_eq!(
            failure::reason(&error("codex", 403, body)),
            "API Error: 403 This Codex subscription account is not allowed to use Codex in its \
             ChatGPT workspace. Ask the workspace's administrator for access, or sign in again \
             and choose another workspace."
        );
        let TurnError::Answered(answer) = error("openai", 403, body) else {
            unreachable!()
        };
        assert_eq!(answer.kind, None);
        assert_eq!(answer.message, body);
    }

    #[test]
    fn plain_antigravity_errors() {
        plain_errors("antigravity");
    }
}
