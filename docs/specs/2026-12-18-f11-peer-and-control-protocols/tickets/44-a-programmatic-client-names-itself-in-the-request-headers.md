---
id: f11-peer-and-control-protocols/44
type: story
title: "A programmatic client names itself in the request headers"
status: draft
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

The entrypoint, the SDK version and the client application that a programmatic client sets reach the Provider request's headers, and the variable that asks for start-up records makes a stream-json run write them. Demo path: run with the SDK variables set and read the headers of the first request.

## Why

Nothing records the entrypoint and SDK identification in the request headers or the start-up records. Spec: f11-peer-and-control-protocols R54.

What the reference does, by static reading:
- Its `User-Agent` on a Provider request is `claude-cli/2.1.337 (external, <entrypoint>[, agent-sdk/<SDK version>][, client-app/<client application>][, workload/<name>])`, and it adds the header `x-client-app` with the client application (`chunk-48dbct1s.js`, `K3`; `chunk-vxc4zt44.js`).
- `CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS` changes the entrypoint on requests only when `CLAUDE_CODE_ENTRYPOINT` is `claude-desktop-3p`, a desktop host (`chunk-48dbct1s.js`, `tXd`).
- With `CLAUDE_CODE_SDK_READS_STARTUP_MARKS` on, stream-json output and no `--sdk-url`, the reference writes a line `{"type":"keep_alive","startup_mark":"<name>"}` for each start-up checkpoint it passes, once each, before the `initialize` response (`chunk-ht86dyvc.js`; `chunk-9p64a4yc.js`, the `keep_alive` description; `chunk-m0qab6mx.js`, which lists 40 names, from `init_after_graceful_shutdown` to `initialize_before_reply`).
- `CLAUDE_CODE_EMIT_STARTUP_TIMING` only turns on the collection of start-up timings for the vendor's analytics event (`chunk-vvhaxbn8.js`, `chunk-kq8bheqb.js`).

By ADR 0004 the names are `RYUZI_ENTRYPOINT` (ADR 0046), `RYUZI_AGENT_SDK_VERSION`, `RYUZI_AGENT_SDK_CLIENT_APP` and `RYUZI_SDK_READS_STARTUP_MARKS`. A recording sets the reference's names and a Ryuzi test sets Ryuzi's.

## Interfaces

Consumes (exists at this ticket's base):
- The Provider adapters' header lists, one module for each Provider's wire identity (existing: `crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs`, ADR 0071), and the product's `User-Agent` `ryuzi/<version>` (existing: `crates/ryuzi-engine/src/identity.rs`).
- The print record writer (existing: `apps/cli/src/adapters/input/print/records.rs`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `User-Agent` and `x-client-app` on the first Provider request are recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, for four print runs with the mock Provider: with none of the three variables, with `CLAUDE_CODE_ENTRYPOINT`, with `CLAUDE_AGENT_SDK_VERSION`, and with all three of `CLAUDE_CODE_ENTRYPOINT`, `CLAUDE_AGENT_SDK_VERSION` and `CLAUDE_AGENT_SDK_CLIENT_APP`. The reference's start-up records are recorded for a stream-json run with `CLAUDE_CODE_SDK_READS_STARTUP_MARKS` set to `1`, and set to `true` if `1` writes none, with one user record on stdin, and for the same run without the variable. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the entrypoint, SDK version and client-application variables, then the headers of Ryuzi's Provider request carry them in the form that open question 1 settles. Verify: a test at AS1 compares the fixture's four cases with the substitutions of open question 1.
- [ ] AC3 Given `RYUZI_SDK_READS_STARTUP_MARKS` set, then stdout holds a `keep_alive` line with `startup_mark` for each checkpoint that open question 2 settles, once each and in the recorded order, before the first stream record. Without the variable stdout holds none. Verify: a test at AS1 compares the fixture's two cases.
- [ ] AC4 The ledger row of R54 in `ledger.md` has the state `delivered` with the new tests as proof. Its gap names no variable of the row except those that open question 3 settles. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records.

## Scope

Owns: control/identification.
Touches shared: the header list of a Provider's wire identity (one entry per header).
Out of scope:
- The headers every request carries (F04).
- The `system/session_state_changed` records and their variables `RYUZI_EMIT_SESSION_STATE_EVENTS` and `RYUZI_SDK_READS_SESSION_STATE`: f01-cli-and-print/21 builds them (f01 R37).
- The `User-Agent` of MCP HTTP and SSE requests: ADR 0050 fixes it as `ryuzi/<version>` with no entrypoint suffix.
- `CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS`, which serves a desktop host (R55, ADR 0076).

## Open questions

This ticket waits for these answers, which change what it builds.

1. In what form do the entrypoint, SDK version and client application reach the Provider request? ADR 0037 says Ryuzi sends `User-Agent: ryuzi/<version>` and no header named after another product, and adds a Ryuzi-named header only when a Ryuzi feature needs one. It does not say whether `User-Agent` takes a suffix or `x-client-app` is sent, or for which Providers.
2. Which of the 40 start-up checkpoint names does Ryuzi write? Most name steps of the reference's own start-up, such as `after_grove_check`.
3. Who owns the variables `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS`, `CLAUDE_CODE_SDK_READS_SESSION_STATE`, `CLAUDE_CODE_EMIT_STARTUP_TIMING` and `CLAUDE_CODE_ENTRYPOINT_ON_REQUESTS`, which the surface list gives to R54?
