---
id: f07-context-and-memory/10
type: story
title: "--system-prompt-snapshot reuses one system prompt for a conversation"
status: ready-for-agent
blocked_by: [09]
covers: [R17]
areas: [context/prompt-snapshot]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: --system-prompt-snapshot reuses one system prompt for a conversation

## Outcome

`--system-prompt-snapshot` records the system prompt once per conversation and reuses it on every request and resume, and the sub-agent switch does the same for sub-agents. Demo path: run with the option, resume, and compare the system field of both runs.

## Why

Nothing records the option, and Ryuzi shows it in help only and keeps no snapshot. Spec: f07-context-and-memory R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md`, when `--system-prompt-snapshot` is given, then the Session is resumed after the working directory changed, in print mode, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/system-prompt-snapshot-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same invocations, then every request and the resumed one carry the recorded system field. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the sub-agent switch of the recording, when a sub-agent starts, then its system prompt is the one recorded once. Verify: the same test.
- [ ] AC4 The ledger row of R17 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/prompt-snapshot.
Touches shared: none.
Out of scope: where a Session is stored (F06).

## Hints (may be stale)

Risk medium: the snapshot is kept with the Session, which F06 owns.

## Open questions

None.
