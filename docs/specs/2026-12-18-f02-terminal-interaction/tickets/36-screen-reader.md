---
id: f02-terminal-interaction/36
type: story
title: "The screen-reader mode draws flat output"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [terminal/screen-reader]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: The screen-reader mode draws flat output

## Outcome

The screen-reader mode (F01's `--ax-screen-reader` root option) and the accessibility variables draw screen-reader output (flat text, no decorative borders or animations, the native cursor) and time its announcements. Demo path: Start with `--ax-screen-reader` and read the output: flat text, no borders or animations and the native cursor.

## Why

R40 is unmeasured: nothing records screen-reader output; Ryuzi shows `--ax-screen-reader` in help only. The root option `--ax-screen-reader` is F01's. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R40 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R40: The screen-reader mode (F01's `--ax-screen-reader` root option) and the accessibility variables draw screen-reader output (flat text, no decorative borders or animations, the native cursor) and time its announcements. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 The ledger row of R40 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/screen-reader.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
