---
id: f05-turns-and-streaming/22
type: story
title: "The silent-turn reminder follows the recorded count and variables"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [turn/silent-reminder]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: The silent-turn reminder follows the recorded count and variables

## Outcome

During a Turn of silent tool calls Ryuzi adds the silent-turn reminder after the recorded number of replies, and the silent-turn variables set it. Demo path: run the new tests and see each recorded request pass.

## Why

Two fixtures record the case, and Ryuzi adds no reminder. Spec: f05-turns-and-streaming R35.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/silent-tools.json` and `tests/fixtures/terminal/silent-tools-120x40.json`, when a Turn runs the recorded silent tool calls, then the request that carries the reminder, its text and its position equal the recordings. Verify: a test at the executable seam and one at the interactive seam compare the fixtures.
- [ ] AC2 The reference's behaviour for each silent-turn variable set to a value and to an invalid value, with the number of replies after which the reminder is added is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given each recorded variable, then the requests sent equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger row of R35 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/silent-reminder.
Touches shared: the request builder (one reminder).
Out of scope: the content of other reminders (F07).

## Hints (may be stale)

The reference names the variable `CLAUDE_CODE_SILENT_TURN_REMINDER` in chunk-apeq4vjx.js.

## Open questions

None.
