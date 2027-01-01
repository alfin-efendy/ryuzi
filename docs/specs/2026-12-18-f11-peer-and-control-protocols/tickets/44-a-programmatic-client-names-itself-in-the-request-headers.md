---
id: f11-peer-and-control-protocols/44
type: story
title: "A programmatic client names itself in the request headers"
status: ready-for-agent
blocked_by: []
covers: [R54]
areas: [control/identification]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: A programmatic client names itself in the request headers

## Outcome

The entrypoint, the SDK version and the client application that a programmatic client sets reach the headers of a request with an Anthropic API key, and the variable that asks for start-up records makes a stream-json run write them. Demo path: run with the SDK variables set and read the headers of the first request.

## Why

Nothing records the entrypoint and SDK identification in the request headers or the start-up records. Spec: f11-peer-and-control-protocols R54.

What the reference does, by static reading:
- Its `User-Agent` on a Provider request is `claude-cli/2.1.337 (external, <entrypoint>[, agent-sdk/<SDK version>][, client-app/<client application>][, workload/<name>])`, and it adds the header `x-client-app` with the client application (`chunk-48dbct1s.js`, `K3`; `chunk-vxc4zt44.js`).
- `CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS` changes the entrypoint on requests only when `CLAUDE_CODE_ENTRYPOINT` is `claude-desktop-3p`, a desktop host (`chunk-48dbct1s.js`, `tXd`).
- With `CLAUDE_CODE_SDK_READS_STARTUP_MARKS` on, stream-json output and no `--sdk-url`, the reference writes a line `{"type":"keep_alive","startup_mark":"<name>"}` for each start-up checkpoint it passes, once each, before the `initialize` response (`chunk-ht86dyvc.js`; `chunk-9p64a4yc.js`, the `keep_alive` description; `chunk-m0qab6mx.js`, which lists 40 names, from `init_after_graceful_shutdown` to `initialize_before_reply`).
- `CLAUDE_CODE_EMIT_STARTUP_TIMING` only turns on the collection of start-up timings for the vendor's analytics event (`chunk-vvhaxbn8.js`, `chunk-kq8bheqb.js`).

The owner decided on 2027-01-01 how Ryuzi does it (ADR 0037, amended that day). The `User-Agent` of a request with an Anthropic API key, also at a base URL of the user's own, takes the three parts in the reference's form behind Ryuzi's own name, and the name of the client's application also goes out as `x-client-app`. A request of a subscription and one to any other Provider stays as it is.

By ADR 0004 the names are `RYUZI_ENTRYPOINT` (ADR 0046), `RYUZI_AGENT_SDK_VERSION`, `RYUZI_AGENT_SDK_CLIENT_APP` and `RYUZI_SDK_READS_STARTUP_MARKS`. A recording sets the reference's names and a Ryuzi test sets Ryuzi's.

## Interfaces

Consumes (exists at this ticket's base):
- The Provider adapters' header lists, one module for each Provider's wire identity (existing: `crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs`, ADR 0071), and the product's `User-Agent` `ryuzi/<version>` (existing: `crates/ryuzi-engine/src/identity.rs`).
- The print record writer (existing: `apps/cli/src/adapters/input/print/records.rs`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `User-Agent` and `x-client-app` on the first Provider request are recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, for four print runs with the mock Provider: with none of the three variables, with `CLAUDE_CODE_ENTRYPOINT`, with `CLAUDE_AGENT_SDK_VERSION`, and with all three of `CLAUDE_CODE_ENTRYPOINT`, `CLAUDE_AGENT_SDK_VERSION` and `CLAUDE_AGENT_SDK_CLIENT_APP`. The reference's start-up records are recorded for a stream-json run with `CLAUDE_CODE_SDK_READS_STARTUP_MARKS` set to `1`, and set to `true` if `1` writes none, with one user record on stdin, and for the same run without the variable. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an Anthropic API key and any of `RYUZI_ENTRYPOINT`, `RYUZI_AGENT_SDK_VERSION` and `RYUZI_AGENT_SDK_CLIENT_APP`, then every request with the key has the `User-Agent` `ryuzi/<version> (external, <entrypoint>, agent-sdk/<SDK version>, client-app/<name>)`, with each part left out whose variable is not set, and `x-client-app: <name>` exactly when the name is set. The same holds at a base URL of the user's own. Given none of the three, then the headers are those of today. Verify: a test at AS1 compares the fixture's four cases with Ryuzi's name and version in place of the reference's.
- [ ] AC3 Given the same variables and a request of a Claude subscription, of OpenAI, of Antigravity, of OpenCode Free, of OpenCode Go or of a tool server, then no header differs from a run without them. Verify: the golden tests of each Provider's identity module run once with the variables set.
- [ ] AC4 Given a value with a line end, another control character or a character outside ASCII, then that part is left out, the request goes out, and the debug log names the variable and not the value. Verify: a unit test of the header for each case, and a test at AS1 for one.
- [ ] AC5 Given `RYUZI_SDK_READS_STARTUP_MARKS` set as in AC1 and stream-json output, then stdout holds the line `{"type":"keep_alive","startup_mark":"<name>"}` for each step that Ryuzi passes, once each, in the recorded order and before the first other record. Ryuzi writes the marks of steps that it has: `init_after_graceful_shutdown`, `init_network_configured`, `action_handler_start`, `action_before_permission_context`, `action_after_input_prompt`, `action_before_setup`, `action_after_setup`, `action_commands_loaded`, `action_mcp_configs_loaded`, `action_after_plugins_init`, `before_connectMcp`, `runHeadless_entry`, `before_loadInitialMessages`, `loadInitialMessages_returned`, `after_loadInitialMessages`, `before_runHeadlessStreaming` and `stdin_listen_started`, and for a resumed Session the six that start with `resume_`. Without the variable stdout holds none. Verify: a test at AS1 compares the fixture's two cases, the names that Ryuzi does not write left out by name.
- [ ] AC6 The ledger row of R54 in `ledger.md` has the state `delivered` with the new tests as proof, or names as its only gap the three marks that start with `initialize_`, which the request of ticket 32 passes. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: control/identification.
Touches shared: the header list of a Provider's wire identity (one entry per header).
Out of scope:
- The headers every request carries (F04).
- The `system/session_state_changed` records and their variables `RYUZI_EMIT_SESSION_STATE_EVENTS` and `RYUZI_SDK_READS_SESSION_STATE`: f01-cli-and-print/21 builds them (f01 R37).
- The `User-Agent` of MCP HTTP and SSE requests: ADR 0050 fixes it as `ryuzi/<version>` with no entrypoint suffix.
- `CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS`, which serves a desktop host (R55, ADR 0076), and `CLAUDE_CODE_EMIT_STARTUP_TIMING`, which only fills an analytics event of the vendor (R39).
- The marks of steps that Ryuzi does not have, which it never writes: the three that start with `preAction_after_`, `action_before_mcp_policy_wait`, `action_after_policy_limits_cold_await` and `before_validateForceLoginOrg` (the vendor's account and its policies), `action_before_listed_mods`, `after_connectMcp_claudeai` (the vendor's connectors), `before_print_import` and `after_print_import` (a module that the reference loads late), `after_grove_check`, the two of the sandbox's start, and `after_modelStrings`.
- `cc_entrypoint` in `metadata.user_id` (2.1.346), which the reference sends through an LLM gateway: a request with an API key holds no `metadata` in Ryuzi.

## Open questions

None.
