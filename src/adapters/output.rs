//! Adapters that read and write state outside the process, and carry requests to Providers: the
//! profile and project files, the global git ignore file, the prompt history, the repository a
//! Workspace is in, the temporary directory, other processes, the Anthropic Messages and OpenAI
//! Chat Completions APIs, and the shell, files and searches Actions use.

pub mod agents;
pub mod anthropic;
pub mod commands;
pub mod credentials;
pub mod files;
mod front_matter;
pub mod git;
pub mod git_ignore;
pub mod history;
mod http;
pub mod instructions;
pub mod openai;
pub mod process;
pub mod profile;
#[cfg(test)]
pub mod recording;
pub mod repository;
mod search;
pub mod settings;
mod sse;
pub mod temporary;
pub mod tools;
