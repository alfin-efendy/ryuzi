---
id: f06-sessions-and-history/15
type: story
title: "Prompt history and the child Session marker"
status: ready-for-agent
blocked_by: []
covers: [R28, R29]
areas: [sessions/history-and-child]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Prompt history and the child Session marker

## Outcome

The shell recalls prompts of earlier launches from `history.jsonl` unless `CLAUDE_CODE_SKIP_PROMPT_HISTORY` is set, and a Session started inside another keeps no transcript unless `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE` is set. Demo path: launch twice and press Up; launch inside a Session and look for a journal.

## Why

The recall of earlier launches' prompts from `history.jsonl` and `CLAUDE_CODE_SKIP_PROMPT_HISTORY` are not proven, and Ryuzi reads neither the child marker nor `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE`. Spec: f06-sessions-and-history R28, R29.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The recall across launches, the skip variable, the child marker and the force variable are recorded as fixtures. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a prompt submitted in an earlier launch, when the next launch presses Up, then the prompt is recalled, and with the skip variable it is neither written nor recalled, as recorded. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 Given the inherited child marker, when a Session starts, then no transcript is kept and the line the reference prints is printed, and with the force variable a transcript is kept. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger rows of R28, R29 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/history-and-child.
Touches shared: the composer history keys (F02).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
