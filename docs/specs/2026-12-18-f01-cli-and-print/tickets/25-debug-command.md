---
id: f01-cli-and-print/25
type: story
title: "The debug command turns on debug logging for the Session"
status: ready-for-agent
blocked_by: [24]
covers: [R47]
areas: [debug/command]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: The debug command turns on debug logging for the Session

## Outcome

`/debug` turns on debug logging for the Session and starts a prompt that diagnoses it with Read, Grep and Glob, and the command is listed. Demo path: type `/debug` in a Session and read the diagnosis prompt.

## Why

No fixture records what `/debug` does, and Ryuzi neither lists nor runs it. Spec: f01-cli-and-print R47.

## Interfaces

Consumes (exists at this ticket's base):
- `the debug log writer that --debug turns on` (from 24)

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/debug` in a Session, with the command list that shows it is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when `/debug` runs in Ryuzi, then debug logging is on for the Session, and the prompt it starts equals the recorded one after the substitutions of the identity ADRs. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the command list, then `/debug` appears with the description the recording holds. Verify: a test of the command list compares the fixture.
- [ ] AC4 The ledger row of R47 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 for the command and its list, and the executable at AS1 for the print run.

## Scope

Owns: debug/command.
Touches shared: the command registry (one entry).
Out of scope: the debug log writer (24) and the command list as a whole (F03).

## Hints (may be stale)

The reference registers it as `name:"debug"` in chunk-q28p4etq.js.

## Open questions

None.
