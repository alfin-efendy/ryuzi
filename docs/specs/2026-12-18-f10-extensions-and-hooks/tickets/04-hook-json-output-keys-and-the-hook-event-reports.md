---
id: f10-extensions-and-hooks/04
type: story
title: "Hook JSON output keys and the hook event reports are read"
status: ready-for-agent
blocked_by: []
covers: [R3, R29]
areas: [hooks/json-output]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Hook JSON output keys and the hook event reports are read

## Outcome

A hook's JSON stdout is read through `suppressOutput`, `stopReason` and the `hookSpecificOutput` members of every event Ryuzi runs, and the two emit variables make a programmatic run report the start and end of Stop and UserPromptSubmit hooks. Demo path: print a hook that returns `{"suppressOutput":true}` and compare the run with its recording.

## Why

`suppressOutput`, `stopReason` and the further event members are not read, one fixture is named by no test, and the two emit variables have no counterpart. Spec: f10-extensions-and-hooks R3, R29.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the two emit variables of the Stop and UserPromptSubmit hook events is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a hook that prints `suppressOutput` or `stopReason`, then the run acts as `tests/fixtures/extensions/user-prompt-submit-json-outputs-print.json` records. Verify: a test at AS1 compares that fixture.
- [ ] AC3 Given a hook that prints members of its event's `hookSpecificOutput`, then each is read as the reference reads it. Verify: a test at AS1 per member.
- [ ] AC4 Given `CLAUDE_CODE_EMIT_STOP_HOOK_EVENTS` or `CLAUDE_CODE_EMIT_USER_PROMPT_SUBMIT_HOOK_EVENTS`, when a print run runs the hook, then the start and end records appear as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger rows of R3, R29 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the stream records and the requests.

## Scope

Owns: hooks/json-output.
Touches shared: none.
Out of scope: The record shapes themselves, which `f01/R26` owns, and the event groups of 05 to 15.

## Open questions

None.
