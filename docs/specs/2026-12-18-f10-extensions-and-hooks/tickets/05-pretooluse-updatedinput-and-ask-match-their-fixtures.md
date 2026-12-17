---
id: f10-extensions-and-hooks/05
type: story
title: "PreToolUse updatedInput and ask match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [hooks/pre-tool-use]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: PreToolUse updatedInput and ask match their fixtures

## Outcome

A PreToolUse hook's `updatedInput` replaces a call's input as the `h2-updated-input` case records, and an `ask` decision asks in the shell as the reference does. Demo path: run the case with an allow rule and an `updatedInput` and compare the call that runs.

## Why

`updatedInput` is pinned only by Ryuzi's own cases, two fixtures are named by no test, and an `ask` decision in the shell is not built. Spec: f10-extensions-and-hooks R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the `h2-updated-input` case of `tests/fixtures/extensions/pretooluse-allow-and-updated-input-print.json`, when a print run replays it, then the call that runs and the requests equal the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC2 Given `tests/fixtures/extensions/pretooluse-ask-with-allow-rule-120x40.json`, when the shell receives an `ask` decision beside an allow rule, then the prompt and the outcome equal the recording. Verify: a test at AS2 compares the fixture.
- [ ] AC3 The ledger row of R5 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 for print runs and AS2 on conhost for the prompt, as the root spec defines them.

## Scope

Owns: hooks/pre-tool-use.
Touches shared: none.
Out of scope: The permission prompts of every tool (F08), and the hooks that run in the shell for other events (16).

## Open questions

None.
