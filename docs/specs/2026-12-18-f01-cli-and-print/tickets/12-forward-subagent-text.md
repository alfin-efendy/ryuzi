---
id: f01-cli-and-print/12
type: story
title: "Print forwards a sub-agent's text with --forward-subagent-text"
status: ready-for-agent
blocked_by: []
covers: [R27]
areas: [print/forward-subagent-text]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Print forwards a sub-agent's text with --forward-subagent-text

## Outcome

`--forward-subagent-text` forwards a sub-agent's text and thinking blocks as records with `parent_tool_use_id` set. Demo path: run a Turn that starts a sub-agent with the option against the mock Provider and read the forwarded records.

## Why

No fixture records the option, and Ryuzi shows it in help only. Spec: f01-cli-and-print R27.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a run that starts a sub-agent, with and without `--forward-subagent-text` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording with the option, when the same run executes in Ryuzi, then the sub-agent's text and thinking records equal the recorded ones, with `parent_tool_use_id` set as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the recording without the option, when the same run executes in Ryuzi without it, then no sub-agent text record is written, as recorded. Verify: the same test, second case.
- [ ] AC4 The ledger row of R27 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: print/forward-subagent-text.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how a sub-agent runs, which belongs to F12.

## Hints (may be stale)

The reference option is declared in chunk-ht86dyvc.js.

## Open questions

None.
