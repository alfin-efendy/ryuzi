---
id: f07-context-and-memory/16
type: story
title: "The file-mention and attachment switches turn the attachments off"
status: ready-for-agent
blocked_by: []
covers: [R26]
areas: [context/attachment-switches]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The file-mention and attachment switches turn the attachments off

## Outcome

The file-mention switch and the attachment switch turn off the attachments of mentions and of queued messages. Demo path: set a switch and submit a prompt with a mention.

## Why

Nothing records the two switches, and Ryuzi reads neither. Spec: f07-context-and-memory R26.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when each switch is set, with a mention and with a queued message, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/attachment-switches-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then each attachment is present or absent as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R26 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/attachment-switches.
Touches shared: none.
Out of scope: queueing messages (F02).

## Hints (may be stale)

Name the switches under the namespace rule of ADR 0004.

## Open questions

None.
