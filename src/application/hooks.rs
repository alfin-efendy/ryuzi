//! What the user's prompt hooks contribute to a Turn.
use std::path::Path;

use super::retry::Interrupt;
use crate::domain::permission::Mode;
use crate::domain::session::Message;

pub struct UserPromptSubmit<'a> {
    pub session_id: &'a str,
    pub transcript_path: &'a Path,
    pub cwd: &'a Path,
    pub prompt_id: &'a str,
    pub mode: Mode,
    pub prompt: &'a str,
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
        &self,
        event: &UserPromptSubmit<'_>,
        interrupt: &Interrupt,
    ) -> Result<Vec<Context>, Blocked>;
}

pub fn check(
    hooks: &dyn PromptHooks,
    event: &UserPromptSubmit<'_>,
    interrupt: &Interrupt,
) -> Result<Option<Message>, Blocked> {
    let paragraphs = hooks
        .run(event, interrupt)?
        .into_iter()
        .map(|context| match context {
            Context::Success(text) => format!("{SUCCESS}{text}"),
            Context::Additional(text) => format!("{ADDITIONAL}{text}"),
        })
        .collect::<Vec<_>>();
    Ok((!paragraphs.is_empty()).then(|| Message::System(paragraphs.join("\n\n"))))
}

const SUCCESS: &str = "UserPromptSubmit hook success: ";
const ADDITIONAL: &str = "UserPromptSubmit hook additional context: ";

/// The first prompt's note shares the environment block on every send, including
/// after resume. Later prompts keep their notes immediately after their own text.
pub fn in_environment(messages: &mut Vec<Message>, environment: &mut String) {
    let Some(first) = messages
        .iter()
        .position(|m| matches!(m, Message::User(_) | Message::ExpandedPrompt { .. }))
    else {
        return;
    };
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
            &self,
            event: &UserPromptSubmit<'_>,
            _: &Interrupt,
        ) -> Result<Vec<Context>, Blocked> {
            if event.prompt == "blocked" {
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
        let mut event = UserPromptSubmit {
            session_id: "s",
            transcript_path: Path::new("s.jsonl"),
            cwd: Path::new("."),
            prompt_id: "p",
            mode: Mode::Default,
            prompt: "hello",
        };
        let interrupt = Interrupt::default();
        let expected = "UserPromptSubmit hook success: first\n\nUserPromptSubmit hook additional context: second";
        assert_eq!(
            check(&Fake, &event, &interrupt).unwrap(),
            Some(Message::System(expected.into()))
        );
        event.prompt = "blocked";
        assert_eq!(
            check(&Fake, &event, &interrupt).unwrap_err().stderr,
            "reason\n"
        );
    }
}
