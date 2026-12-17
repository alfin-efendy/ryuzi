---
id: f10-extensions-and-hooks/20
type: story
title: "Print runs a skill or a custom command from the prompt"
status: ready-for-agent
blocked_by: []
covers: [R34, R45]
areas: [skills/slash-invocation]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Print runs a skill or a custom command from the prompt

## Outcome

`-p "/<name> <arguments>"` runs a skill or a custom command, and a command's `allowed-tools` and `model` front matter are compared with the reference. Demo path: run `ryuzi -p "/name arg"` and read the request.

## Why

Print mode runs no command, and the front matter of a command is not compared. Spec: f10-extensions-and-hooks R34, R45.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/extensions/slash-skill-and-command-print.json`, when `-p "/<name> <arguments>"` runs, then the request carries the skill or command with its placeholders replaced, as recorded. Verify: a test at AS1 compares that fixture.
- [ ] AC2 Given a command with `allowed-tools` and `model` in its front matter, then both act on the run as recorded. Verify: a test at AS1.
- [ ] AC3 The ledger rows of R34, R45 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests.

## Scope

Owns: skills/slash-invocation.
Touches shared: none.
Out of scope: The shell's slash menu, which is delivered, and the command table (F03).

## Open questions

None.
