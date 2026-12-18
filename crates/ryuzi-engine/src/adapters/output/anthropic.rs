//! The Anthropic Messages API: one streamed request per prompt, carrying the history before it,
//! configured from the Provider's own environment variables (ADR 0008). Ryuzi identifies itself
//! with its own User-Agent and sends no other client's headers (ADR 0017); the user's own
//! `ANTHROPIC_CUSTOM_HEADERS` are sent after them. Claude subscription requests are the
//! ADR 0017 amendment's exception: they carry the first-party client identity the
//! subscription backend requires (see `identity`).

mod client;
pub(super) mod identity;
mod plan_headers;
mod request;
mod stream;
mod subscription;
mod thinking;

pub use client::Anthropic;
#[cfg(test)]
pub(super) use plan_headers::answered;
pub use request::tool_result_json;

#[cfg(test)]
pub(super) use crate::comparator::USER_AGENT as PLAN_USER_AGENT;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::identity::{
        body_has_one_hour_cache, plan_catalog_beta, select_plan_beta, stainless_arch_name,
        stainless_os_name,
    };

    #[test]
    fn stainless_arch_name_maps_each_architecture_and_falls_back_to_other() {
        assert_eq!(stainless_arch_name("x86_64"), "x64");
        assert_eq!(stainless_arch_name("aarch64"), "arm64");
        assert_eq!(stainless_arch_name("x86"), "x86");
        assert_eq!(stainless_arch_name("riscv64"), "other");
    }

    #[test]
    fn stainless_os_name_maps_each_system_and_falls_back_to_other() {
        assert_eq!(stainless_os_name("macos"), "MacOS");
        assert_eq!(stainless_os_name("windows"), "Windows");
        assert_eq!(stainless_os_name("linux"), "Linux");
        assert_eq!(stainless_os_name("freebsd"), "FreeBSD");
        assert_eq!(stainless_os_name("openbsd"), "Other");
    }

    #[test]
    fn plan_beta_is_shape_matched_and_uses_installed_flags() {
        let base = select_plan_beta("claude-opus-5-5", &json!({}));
        assert!(base.contains("claude-code-20250219"));
        assert!(base.contains("oauth-2025-04-20"));
        assert!(base.contains("effort-2025-11-24"));
        assert!(base.contains("inline-tools-2026-09-15"));
        assert!(base.contains("per-turn-control-2026-07-01"));
        assert!(!base.contains("token-efficient-tools-2026-03-28"));
        assert!(!base.contains("code-execution-2025-08-25"));
        assert!(!base.contains("fine-grained-tool-streaming-2025-05-14"));
        assert_eq!(select_plan_beta("", &json!({})), plan_catalog_beta());

        let simple = select_plan_beta(
            "claude-haiku-4-5",
            &json!({"system": "s", "tools": [{"name": "Read"}],
                "messages": [{"role": "user", "content": "hi"}]}),
        );
        assert!(simple.contains("advisor-tool-2026-03-01"));
        assert!(simple.contains("cache-diagnosis-2026-04-07"));
        assert!(!simple.contains("advanced-tool-use-2025-11-20"));
        assert!(!simple.contains("effort-2025-11-24"));

        let mid = select_plan_beta(
            "claude-haiku-4-5",
            &json!({"messages": [
                {"role": "user", "content": "hi"},
                {"role": "system", "content": "x"}
            ]}),
        );
        assert!(!mid.contains("mid-conversation-system-2026-04-07"));
        // Haiku carries `claude-code` with or without tools, after the base list.
        assert!(mid.contains("prompt-caching-scope-2026-01-05,claude-code-20250219,"));
        assert!(!mid.starts_with("claude-code-20250219"));

        // The builder's order (AUDIT.md M4) for an agentic body on each Model family.
        let agent = json!({"system": "s", "tools": [{"name": "Read"}], "messages": [
            {"role": "user", "content": "hi"},
            {"role": "system", "content": "x"}
        ]});
        let base = "oauth-2025-04-20,interleaved-thinking-2025-05-14,redact-thinking-2026-02-12,\
                    context-management-2025-06-27,prompt-caching-scope-2026-01-05";
        assert_eq!(
            select_plan_beta("claude-haiku-4-5", &agent),
            format!(
                "{base},claude-code-20250219,mid-conversation-tool-changes-2026-07-01,\
                 advisor-tool-2026-03-01,thinking-token-count-2026-05-13,cache-diagnosis-2026-04-07"
            )
        );
        assert_eq!(
            select_plan_beta("claude-sonnet-5", &agent),
            format!(
                "claude-code-20250219,{base},inline-tools-2026-09-15,advisor-tool-2026-03-01,\
                 thinking-token-count-2026-05-13,advanced-tool-use-2025-11-20,effort-2025-11-24,\
                 cache-diagnosis-2026-04-07"
            )
        );
        assert_eq!(
            select_plan_beta("claude-opus-5-5", &agent),
            format!(
                "claude-code-20250219,{base},per-turn-control-2026-07-01,\
                 mid-conversation-tool-changes-2026-07-01,inline-tools-2026-09-15,\
                 advisor-tool-2026-03-01,thinking-token-count-2026-05-13,\
                 advanced-tool-use-2025-11-20,effort-2025-11-24,cache-diagnosis-2026-04-07"
            )
        );
        // `extended-cache-ttl` only with a one-hour cache time, after `fast-mode`.
        let mut hour = agent.clone();
        hour["speed"] = json!("fast");
        hour["system"] = json!([{"type": "text", "text": "s",
            "cache_control": {"type": "ephemeral", "ttl": "1h"}}]);
        assert!(select_plan_beta("claude-opus-5-5", &hour).ends_with(
            "effort-2025-11-24,fast-mode-2026-02-01,extended-cache-ttl-2025-04-11,\
             cache-diagnosis-2026-04-07"
        ));
    }

    #[test]
    fn the_one_hour_cache_is_found_on_tools_and_message_content() {
        let hour = json!({"type": "ephemeral", "ttl": "1h"});
        let five = json!({"type": "ephemeral", "ttl": "5m"});
        assert!(body_has_one_hour_cache(
            &json!({"tools": [{"name": "Read", "cache_control": hour}]})
        ));
        assert!(body_has_one_hour_cache(&json!({"messages": [
            {"role": "user", "content": [{"type": "text", "text": "hi", "cache_control": hour}]}
        ]})));
        assert!(!body_has_one_hour_cache(&json!({
            "system": [{"type": "text", "text": "s", "cache_control": five}],
            "tools": [{"name": "Read", "cache_control": five}],
            "messages": [{"role": "user",
                "content": [{"type": "text", "text": "hi", "cache_control": five}]}]
        })));
    }
}
