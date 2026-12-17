---
id: f07-context-and-memory/23
type: story
title: "/compact reports too little conversation and a failed summary as recorded"
status: ready-for-agent
blocked_by: []
covers: [R36]
areas: [compaction/messages]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: /compact reports too little conversation and a failed summary as recorded

## Outcome

`/compact` with too little conversation, or a failed summary, reports the recorded message and leaves the history intact, and the compaction switch disables the command. Demo path: run `/compact` in a new Session and read the message.

## Why

The reference's messages are not recorded, and Ryuzi reads no compaction switch. Spec: f07-context-and-memory R36.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `/compact` runs with too little conversation, a summary request fails, and the compaction switch is set, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/compact-messages-120x40.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then each message equals the recording with the prose of Ryuzi's own (ADR 0025) and the history is intact. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given the switch is set, when `/compact` runs, then the command is disabled as recorded. Verify: the same test.
- [ ] AC4 The ledger row of R36 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: compaction/messages.
Touches shared: none.
Out of scope: automatic compaction (24).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_compaction.rs`.

## Open questions

None.
