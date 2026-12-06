//! Adapters that read and write state outside the process, and carry requests to Providers: the
//! profile and project files, and the Anthropic Messages API.

pub mod anthropic;
mod http;
pub mod profile;
pub mod settings;
