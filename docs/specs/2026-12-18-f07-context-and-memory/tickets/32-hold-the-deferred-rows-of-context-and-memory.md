---
id: f07-context-and-memory/32
type: story
title: "Hold the deferred rows of context and memory"
status: draft
blocked_by: []
covers: [R41, R45]
areas: [context/deferred]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: Hold the deferred rows of context and memory

## Outcome

The two deferred rows (the compaction settings that a desktop host sends, and account, organization and team memory) are held until their phase. Demo path: none until the server and web-app phase has begun.

## Why

Both rows are deferred to the server and web-app phase (D5, D6 of the spec). Spec: f07-context-and-memory R41, R45.

The ticket also holds one variable of R30, `ENABLE_PROMPT_CACHING_1H_BEDROCK`. It acts on Amazon Bedrock alone, so it is built with that platform after the first release (D22 of `../spec.md`, product-parity/D52).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the phase of each row has begun, when it is built, then each row's behaviour equals its recording. Verify: waits for the hosts spec of the server and web-app phase, which restates this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until the hosts spec exists.

## Scope

Owns: context/deferred.
Touches shared: none.
Out of scope: everything before the server and web-app phase.

## Open questions

- The hosts spec of the server and web-app phase does not exist yet. This story is rewritten, and its criteria restated, when that spec is approved.
