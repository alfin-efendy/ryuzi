---
id: f04-provider-access-and-models/34
type: story
title: "Sign in to OpenCode Go with a device code"
status: ready-for-agent
blocked_by: [33]
covers: [R64]
areas: [access/go-device]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: Sign in to OpenCode Go with a device code

## Outcome

Demo path: Choose OpenCode account in `/connect`, complete the challenge and see only Go Models available to that organization.

## Why

A Console identity alone gives no evidence of Go access. Spec: f04-provider-access-and-models R64 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The Login worker, subscription warning and protected store (existing).
- `Go catalog in source order with exact ID, selected API, limits, capabilities, family and prices` (from 33)
Produces (exact):
- `Go device grant with account revision, organization, expiry and allowed Model IDs` as specified in R64.

## Acceptance criteria

- [ ] AC1 OpenCode account precedes API key. Show the suppressible nonblocking warning at login and once per active Session. POST JSON to `https://opencode.ai/console/auth/device/code` with `client_id` equal to `opencode-cli` and `supports_org_scope` true. Only the pending screen shows the resolved verification link and user code. Verify: compare frames and request headers and body with R64.
- [ ] AC2 Poll `/auth/device/token` with the device grant URN, device code and client ID after each interval. Pending preserves the delay and each slow-down adds five seconds. Verify: a stub with interval 2, pending and two slow-down replies sees waits of 2, 2, 7 and 12 seconds.
- [ ] AC3 Cancellation, denial, expiry, unsafe links, incomplete replies and late success save nothing. Verify: advance a fake clock, cancel during a poll and check request counts, existing accounts and output for leaks.
- [ ] AC4 Fetch `/api/user` and `/api/orgs` with the access Bearer. Select exact `org_id`, else the first name then ID. Only `/api/v2/config` also receives `x-org-id`. Missing membership, config 404 or no common Go Model blocks access visibly. Verify: record scoped, unscoped, tied and absent cases with no key exchange or inference.
- [ ] AC5 Persist R64's protected fields, intersect effective IDs with the public catalog and open the picker without replacing a usable Active Model. Verify: reopen under DPAPI, inspect the selected label and permitted IDs, and confirm no codes, tokens, email or organization ID leak into records.
- [ ] AC6 The R64 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS2 panel, AS3 loopback Console and catalog, AS6 isolated DPAPI. Use synthetic grants. The separate owner check waits for inference.

## Scope

Owns: access/go-device.
Touches shared: sign-in worker, credential kind and picker access.
Out of scope: token rotation, logout and inference.

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/enrollment.rs:858–945`. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/plugin/provider/opencode.ts:36–56,104–145,197–199,465–477,590–621,795–878`, `core/src/console-access.ts:7–23`, `core/src/config/plugin/provider.ts:173–217,233–247`, `core/src/model-resolver.ts:527–542`. Use the synthetic config in R64.

## Open questions

None.
