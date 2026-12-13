//! Adapters that read and write state outside the process, and carry requests to Providers: the
//! profile and project files, the instruction files, the global git ignore file, the prompt
//! history, the Session journal, the repository a Workspace is in and what git says about it, the
//! plugins and marketplaces on disk, the temporary directory, other processes, the Anthropic
//! Messages and OpenAI Chat Completions APIs, and the shell, files and searches Actions use.

pub mod agents;
pub mod anthropic;
pub mod antigravity;
pub mod catalog;
pub mod commands;
pub mod credentials;
mod digest;
pub mod enrollment;
pub mod files;
mod front_matter;
pub mod git;
pub mod git_ignore;
pub mod history;
mod http;
pub mod instructions;
pub mod journal;
pub mod loopback;
pub mod openai;
pub mod opencode;
pub mod plan;
pub mod plugins;
pub mod process;
pub mod profile;
pub mod quota;
#[cfg(test)]
pub mod recording;
pub mod repository;
mod search;
pub mod settings;
mod sse;
pub mod temporary;
pub mod tools;
mod web_fetch;

/// User content for Providers that take a single text prompt, including reminders
/// only at the first prompt. The literal slash invocation stays in the transcript.
fn plain_prompt(
    message: &crate::domain::session::Message,
    first: &mut bool,
    reminders: &[String],
) -> (bool, String) {
    use crate::domain::session::Message;
    let first = std::mem::take(first);
    let prompt = match message {
        Message::User(text) => text.clone(),
        Message::ExpandedPrompt { metadata, body, .. } => format!("{metadata}\n{body}"),
        _ => unreachable!("only submitted prompts have a prompt body"),
    };
    let text = if first && !reminders.is_empty() {
        format!("{}\n\n{prompt}", reminders.join("\n\n"))
    } else {
        prompt
    };
    (first, text)
}
