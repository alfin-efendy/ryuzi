---
id: f06-sessions-and-history/06
type: story
title: "A reopened Session reports its running model usage and reopens a shell Session in print"
status: ready-for-agent
blocked_by: []
covers: [R11, R13]
areas: [sessions/reopen-print]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: A reopened Session reports its running model usage and reopens a shell Session in print

## Outcome

`modelUsage` of a reopened, continued or forked Session follows the recording, and `-c -p` and `--resume <id> -p` of a shell Session answer as recorded. Demo path: reopen each and compare with its fixture.

## Why

A reopened Session reports this run's token counts in `modelUsage`, not the running counts (ADR 0049), and no test compares the print reopen of a shell Session. Spec: f06-sessions-and-history R11, R13.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 `tests/fixtures/sessions/print-reopen-model-usage.json` and `tests/fixtures/sessions/print-reopen-shell-session.json` are read against ADR 0049, and where Ryuzi keeps a difference, the pull request names the ADR. Verify: manual: the pull request names each difference and its ADR.
- [ ] AC2 Given a reopened, continued or forked Session, when its JSON result is written, then `modelUsage` equals the recording after the substitutions of ADR 0049. Verify: a test at the executable seam compares `tests/fixtures/sessions/print-reopen-model-usage.json`.
- [ ] AC3 Given a Session made in the shell, when `-c -p` and `--resume <id> -p` reopen it, then stdout, stderr and the exit status equal the recording. Verify: a test at the executable seam compares `tests/fixtures/sessions/print-reopen-shell-session.json`.
- [ ] AC4 The ledger rows of R11, R13 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider.

## Scope

Owns: sessions/reopen-print.
Touches shared: the result writer (F01).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
