//! The comparator build followed by Claude subscription requests (ADR 0017).

macro_rules! version {
    () => {
        "2.1.337"
    };
}

pub const VERSION: &str = version!();
pub const USER_AGENT: &str = concat!("claude-cli/", version!(), " (external, cli)");
pub const SDK_PACKAGE_VERSION: &str = "0.128.0";
pub const RUNTIME_VERSION: &str = "v26.12.1";

/// Claude Code's build-fingerprint salt for the `cc_version` suffix.
pub const FINGERPRINT_SALT: &str = "59cf53e54c78";

/// Tool names the first-party client itself offers; a Session tool already
/// carrying one keeps its name on a subscription request.
pub const BUILTIN_TOOLS: [&str; 20] = [
    "Task",
    "TaskOutput",
    "TaskStop",
    "TaskCreate",
    "TaskGet",
    "TaskUpdate",
    "TaskList",
    "Bash",
    "Glob",
    "Grep",
    "Read",
    "Edit",
    "Write",
    "NotebookEdit",
    "WebFetch",
    "WebSearch",
    "AskUserQuestion",
    "Skill",
    "EnterPlanMode",
    "ExitPlanMode",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_matches_the_comparator_build() {
        assert_eq!(VERSION, "2.1.337");
        assert_eq!(USER_AGENT, "claude-cli/2.1.337 (external, cli)");
    }
}
