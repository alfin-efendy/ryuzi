---
id: f01-cli-and-print/26
type: story
title: "Write the hosted and remote records"
status: draft
blocked_by: []
covers: [R39, R42]
areas: [stream/hosted-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: Write the hosted and remote records

## Outcome

The hosted and remote capabilities write their `system` records (`bridge_state`, `bridge_status`, `cloud_session_delta`, `cloud_session_status`, `mirror_error`, `code_change_published`, `feedback_draft_queued`, `voice_call_talk`, and `upgrade_relay_marker`, which the surface list also gives to R39), and the remote I/O transport writes `keep_alive` records. Demo path: none until the hosts spec of the server and web-app phase exists.

## Why

Both rows are deferred to the server and web-app phase by ADR 0076 (product-parity D5 and D19). Ryuzi builds nothing against the vendor's services. Spec: f01-cli-and-print R39, R42.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own hosts, when a hosted or remote capability runs, then its record is written with the reference's keys. Verify: waits for the hosts spec of the server and web-app phase, which restates this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until the hosts spec exists.

## Scope

Owns: stream/hosted-records.
Touches shared: none.
Out of scope: everything before the server and web-app phase.

## Open questions

- The hosts spec of the server and web-app phase does not exist yet. This story is rewritten, and its criteria restated, when that spec is approved.
