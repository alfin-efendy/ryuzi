---
id: f01-cli-and-print/34
type: story
title: "A change of the subscription limit writes rate_limit_event"
status: ready-for-agent
blocked_by: []
covers: [R41]
areas: [stream/rate-limit-event]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: A change of the subscription limit writes rate_limit_event

## Outcome

A stream-json run on an Anthropic subscription account writes a `rate_limit_event` record when the account's limit changes. Demo path: run stream-json print against the mock Provider with a stored subscription sign-in and the unified limit headers.

## Why

R41 waited for a recording that needs a sign-in, which the measuring rules forbid. The shape can be read instead: chunk-zm3v3y1y.js, `x3l` with `V4r`, writes `{type, rate_limit_info, uuid, session_id}`. `rate_limit_info` starts with `status` and adds `resetsAt`, `rateLimitType`, `utilization`, `overageStatus`, `overageResetsAt`, `overageDisabledReason` and `isUsingOverage`, each only when it is known. `tests/fixtures/print/rate-limit-unified-200.json` records that an API key writes none. Spec: f01-cli-and-print R41.

## Interfaces

Consumes (exists at this ticket's base):
- The limit headers that the Anthropic adapter reads (`crates/ryuzi-engine/src/adapters/output/anthropic/plan_headers.rs`) and a subscription account in the protected store (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given a run on a subscription account, when a reply carries the unified limit headers for the first time, then one `rate_limit_event` stands at the place in the stream where the source writes it, with the members and the order of `V4r`. The pull request quotes the source for the place and for the rule that decides what counts as a change. Verify: a test at the executable seam with a seeded sign-in and the mock Provider.
- [ ] AC2 Given a second reply with the same status, then no second record is written. Given a reply whose status, window or reset time differs, then one is. Verify: the same test with three replies.
- [ ] AC3 Given an API key, another Provider, or json or text output, then no such record is written. Verify: `unified_rate_limit_headers_on_a_reply_write_no_rate_limit_event` passes, and a test for each other case.
- [ ] AC4 Given a header whose value cannot be read, then its member is left out and the run goes on. Verify: a unit test of the adapter.
- [ ] AC5 The ledger row of R41 has the state `partial`, names the tests, and its gap says that no recording of a signed-in reference exists. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec against the mock Provider with synthetic sign-in data. No live run.

## Scope

Owns: stream/rate-limit-event.
Touches shared: none.
Out of scope: the limits of other Providers, for which the reference has no names, and the quota screens of F04.

## Open questions

None.
