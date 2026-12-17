---
id: f02-terminal-interaction/40
type: story
title: "Mobile push, the feedback survey, push-to-talk and cloud artifacts"
status: draft
blocked_by: []
covers: [R36, R39, R68, R69]
areas: [terminal/hosted-capabilities]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: Mobile push, the feedback survey, push-to-talk and cloud artifacts

## Outcome

Push notifications to the mobile app, the session quality survey and its rating keys, the push-to-talk key and Ctrl+] for a cloud artifact work with Ryuzi's own hosts. Demo path: none until the hosts spec of the server and web-app phase exists.

## Why

All four rows are deferred to the server and web-app phase. Spec: f02-terminal-interaction R36, R39, R68, R69.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own hosts, when one of the four capabilities runs, then it behaves as the reference's row says. Verify: waits for the hosts spec of the server and web-app phase, which restates this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until the hosts spec exists.

## Scope

Owns: terminal/hosted-capabilities.
Touches shared: none.
Out of scope: everything before the server and web-app phase.

## Open questions

- The hosts spec of the server and web-app phase does not exist yet. This story is rewritten, and its criteria restated, when that spec is approved.
