//! What the user's startup and prompt hooks contribute to a Turn.
use std::path::Path;

use super::retry::Interrupt;
use crate::domain::permission::Mode;
use crate::domain::session::Message;

#[derive(Clone, Copy)]
pub enum Hook<'a> {
    SessionStart,
    UserPromptSubmit {
        prompt_id: &'a str,
        mode: Mode,
        prompt: &'a str,
    },
}

pub struct Input<'a> {
    pub session_id: &'a str,
    pub transcript_path: &'a Path,
    pub cwd: &'a Path,
    pub profile: &'a Path,
    pub hook: Hook<'a>,
}

pub enum Outcome {
    Success,
    Error,
    Cancelled,
}

pub enum Progress<'a> {
    NoShell,
    Started,
    Finished {
        stdout: &'a str,
        stderr: &'a str,
        exit_code: i32,
        outcome: Outcome,
    },
}

pub enum Context {
    Success(String),
    Additional(String),
}

#[derive(Debug)]
pub struct Blocked {
    pub command: String,
    pub stderr: String,
}

pub trait PromptHooks {
    fn run(
        &mut self,
        input: &Input<'_>,
        interrupt: &Interrupt,
        report: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Vec<Context>, Blocked>;
}

pub fn check(
    hooks: &mut dyn PromptHooks,
    input: &Input<'_>,
    interrupt: &Interrupt,
    report: &mut dyn FnMut(Progress<'_>),
) -> Result<Option<Message>, Blocked> {
    let paragraphs = hooks
        .run(input, interrupt, report)?
        .into_iter()
        .map(|context| match context {
            Context::Success(text) if matches!(input.hook, Hook::SessionStart) => {
                format!("{STARTUP}{text}")
            }
            Context::Success(text) => format!("{SUCCESS}{text}"),
            Context::Additional(text) => format!("{ADDITIONAL}{text}"),
        })
        .collect::<Vec<_>>();
    Ok((!paragraphs.is_empty()).then(|| Message::System(paragraphs.join("\n\n"))))
}

const STARTUP: &str = "SessionStart:startup hook success: ";
const SUCCESS: &str = "UserPromptSubmit hook success: ";
const ADDITIONAL: &str = "UserPromptSubmit hook additional context: ";

/// The first prompt carries the startup and prompt notes in journal order.
/// They surround the environment on every send, including after resume.
pub fn in_environment(messages: &mut Vec<Message>, environment: &mut String) {
    let Some(first) = messages
        .iter()
        .position(|m| matches!(m, Message::User(_) | Message::ExpandedPrompt { .. }))
    else {
        return;
    };
    if let Some(Message::System(text)) = messages.get(first + 1) {
        if text.starts_with(STARTUP) {
            environment.insert_str(0, &format!("{text}\n\n"));
            messages.remove(first + 1);
        }
    }
    if let Some(Message::System(text)) = messages.get(first + 1) {
        if text.starts_with(SUCCESS) || text.starts_with(ADDITIONAL) {
            environment.push_str("\n\n");
            environment.push_str(text);
            messages.remove(first + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;

    impl PromptHooks for Fake {
        fn run(
            &mut self,
            input: &Input<'_>,
            _: &Interrupt,
            _: &mut dyn FnMut(Progress<'_>),
        ) -> Result<Vec<Context>, Blocked> {
            if matches!(
                input.hook,
                Hook::UserPromptSubmit {
                    prompt: "blocked",
                    ..
                }
            ) {
                return Err(Blocked {
                    command: "check".into(),
                    stderr: "reason\n".into(),
                });
            }
            Ok(vec![
                Context::Success("first".into()),
                Context::Additional("second".into()),
            ])
        }
    }

    #[test]
    fn prompt_hook_context_and_block() {
        let event = |prompt| Input {
            session_id: "s",
            transcript_path: Path::new("s.jsonl"),
            cwd: Path::new("."),
            profile: Path::new("."),
            hook: Hook::UserPromptSubmit {
                prompt_id: "p",
                mode: Mode::Default,
                prompt,
            },
        };
        let interrupt = Interrupt::default();
        let expected = "UserPromptSubmit hook success: first\n\nUserPromptSubmit hook additional context: second";
        assert_eq!(
            check(&mut Fake, &event("hello"), &interrupt, &mut |_| {}).unwrap(),
            Some(Message::System(expected.into()))
        );
        assert_eq!(
            check(&mut Fake, &event("blocked"), &interrupt, &mut |_| {})
                .unwrap_err()
                .stderr,
            "reason\n"
        );
    }
}
