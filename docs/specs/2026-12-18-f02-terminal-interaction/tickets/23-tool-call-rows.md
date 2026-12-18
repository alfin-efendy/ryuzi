---
id: f02-terminal-interaction/23
type: story
title: "A tool call row wider than the screen wraps as the reference wraps it"
status: ready-for-agent
blocked_by: []
covers: [R15]
areas: [screen/tool-call-rows]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: A tool call row wider than the screen wraps as the reference wraps it

## Outcome

A tool call is drawn as its call row and an indented result row, and a call row wider than the screen wraps as the reference wraps it. Demo path: At 120x40, let the Model call `Read` with a path of 150 characters and call `Bash` with a command of 150 characters that the user refuses, and compare both call rows with the recording.

## Why

R15 is partial: a Bash call row wider than the screen is clipped at the screen's edge where the reference is said to wrap it (the parity check of 2026-12-13), and no recording of a wide call row exists under `tests/fixtures/`. Spec: f02-terminal-interaction R15.

## Interfaces

Consumes (exists at this ticket's base):
- The call row and result row drawing in `apps/cli/src/adapters/input/tui/view.rs`, with the test `a_long_result_wraps_five_cells_in_across_the_whole_width` (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's call rows wider than the screen are recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder: a `Read` call with a path of 150 characters, a `Bash` call with a command of 150 characters that is refused at its permission prompt, and each of them with wide characters among the characters. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R15: Given the AC1 recording, then Ryuzi draws the call row of each case with the same wrapped rows, the same indent of the continuation rows and the same result row. Verify: a test at the AS2 seam compares the AC1 fixture at 120x40.
- [ ] AC3 Given a call row that fits the screen, then it is drawn as before. Verify: the existing tests of `view.rs` pass unchanged.
- [ ] AC4 The ledger row of R15 in `ledger.md` has the state `delivered` with the new test as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- The words of the call row name the tool and its input as the reference names them, such as `Bash command` and `Read 1 file` (ADR 0025 keeps the terminal rows that name a tool or its input). Only the product's identity in a row changes (ADR 0003).
- A wide character that falls on the screen's edge is placed as the AC1 recording places it.

## Scope

Owns: screen/tool-call-rows.
Touches shared: none.
Out of scope: the rows of other tickets of this set, the permission prompt's own layout (F08), and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. A Bash call that really runs starts a shell, which the harness's sandbox cannot run, so the case refuses the call at its prompt (a call that is only asked about is not affected). The `Read` case starts no shell. The harness launches the reference at 120x40.
- `tools/conpty-capture/README.md` lists the step actions.

## Open questions

None.
