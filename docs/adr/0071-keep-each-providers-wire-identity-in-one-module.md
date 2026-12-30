# 0071. Keep each Provider's wire identity in one module

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: process (agent's call)
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

None recorded.

## Decision

Each Provider's wire identity lives in one module: `crates/ryuzi-engine/src/identity.rs` holds Ryuzi's own product, command, version, user agent and MCP client name and title; `crates/ryuzi-engine/src/comparator.rs` holds the comparator build's version, user agent, runtime and SDK versions, fingerprint salt and built-in tool names; and each Provider has an `identity.rs` under `crates/ryuzi-engine/src/adapters/output/` (`anthropic`, `openai`, `antigravity`, `opencode`). A Provider's module holds what its requests and sign-in send as identity: the endpoints it calls, its client strings and user agents, the names and values of its headers with the builders that return them in wire order (the Anthropic lanes, beta selection and platform values; the OpenAI and ChatGPT chat, Responses, catalog, usage, token and revoke requests and the Codex client and installation values; the Antigravity generation, catalog, quota, bootstrap, userinfo and token headers and its client metadata; the OpenCode free seven-header form and its catalog and session headers), and the sign-in client its enrollment uses (identifier, scopes and redirect).

## Options not chosen

None recorded.

## Consequences

The golden tests beside each identity module capture each request's head on a loopback listener, so that moving identity text cannot change a request unnoticed. The guard test `wire_identity_stays_home` scans `src` outside those six files and fails when such identity text appears there, skipping comments and test code. A later change to what a Provider is sent is made in that Provider's `identity.rs` and shows as a changed golden test.

## Evidence

Evidence: the golden tests in `crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs` (`messages`, `count_and_bootstrap`, `models`, `usage_and_plan`, `token_refresh_revoke`), `openai/identity.rs` (`chat_headers`, `responses_headers`, `catalog_headers`, `usage_headers`, `token_refresh_and_revoke_headers`), `antigravity/identity.rs` (`generation_headers`, `catalog_probe_and_quota_headers`, `bootstrap_headers`, `token_and_refresh_headers`) and `opencode/identity.rs` (`free_messages`, `free_chat`, `free_responses`, `model_list`, `zen_probes`), and the tests `wire_identity_stays_home` and `guard_resumes_after_test_items` in `crates/ryuzi-engine/src/identity/wire_tests.rs`.
