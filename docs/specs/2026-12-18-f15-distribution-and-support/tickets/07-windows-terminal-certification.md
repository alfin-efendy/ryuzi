---
id: f15-distribution-and-support/07
type: story
title: "A harness that drives Windows Terminal"
status: cancelled
blocked_by: []
covers: []
areas: [certification/wt-harness]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: A harness that drives Windows Terminal

## Outcome

Cancelled on 2027-01-01: no program drives the window of Windows Terminal, because a visible window takes the focus of the desktop. The console host that Windows Terminal brings, which ticket 10 gives to the capture tool, is the proof for R23, and a person goes through the checklist of ticket 15 (D14 of `../spec.md`, product-parity/D51). The number 07 stays with this file. The rest of this file is the text before the cancellation.

A harness runs a scenario of `tools/conpty-capture` in Windows Terminal itself, sends the scenario's keys and writes the visible rows after each step. Ticket 08 runs the AS2 cases with it. Demo path: the harness's test on a trivial program.

## Why

R23 is `unmeasured` and this is its first half: every AS2 comparison runs on conhost until this certification, because the harness could not launch the console host that Windows Terminal bundles (ADR 0001, product-parity/D12, product-parity/D33, `tools/conpty-capture/README.md`). Ticket 10 gives `tools/conpty-capture` that console host without a window. It is not Windows Terminal itself, which draws the cells and takes the keys, so this ticket stays. Spec: f15-distribution-and-support R23.

## Interfaces

Consumes (exists at this ticket's base):
- The scenario file and the steps of `tools/conpty-capture` (`keys`, `text`, `paste`, `resize`, `waitFor`, `snapshot` and the others of its README), which the AS2 tests build in `apps/cli/tests/common/shell.rs` (existing).

Produces (exact, because 08 builds on it):
- `<command> <scenario.json> <new-output-dir>`: a command in a new package under `tools/`, which takes the arguments of `conpty-capture` and starts the scenario's program in Windows Terminal. Its name is the builder's choice.
- The output folder holds `steps.jsonl`, one record per step with the step's label, its outcome, the visible rows and the cursor, and `result.json`, with the program's exit status and the value of `WT_SESSION` that the program saw.

## Acceptance criteria

- [ ] AC1 Given Windows Terminal and a trivial program that prints a marker and echoes the keys it gets, when the harness runs a scenario with the steps `waitFor`, `text`, `keys` and `snapshot`, then `steps.jsonl` holds the marker and the echoed keys in the visible rows of the matching step, and `result.json` holds the program's exit status. Verify: the harness's own test.
- [ ] AC2 Given the same program, when it runs through the harness and through `conpty-capture` with no `WT_SESSION` in the scenario's `env`, then `result.json` of the first run holds a non-empty `WT_SESSION` and the second holds none. Verify: the harness's own test.
- [ ] AC3 Given a scenario file that an AS2 test of Ryuzi builds, when the harness runs it with `ryuzi`, then the program starts, the steps run and `steps.jsonl` holds one record for each. Verify: the harness's own test with one existing scenario.
- [ ] AC4 Given a window smaller than the layout needs, then the harness reports the size it got in `result.json`. Verify: the harness's own test.
- [ ] AC5 While a scenario runs, the foreground window of the desktop does not change and no more than one new Windows Terminal window is open at once. Verify: the harness's own test reads the foreground window before and after, and counts the windows.

## Test seam

AS2 of the root spec in Windows Terminal.

## Edge cases to pin

- The `WT_SESSION` variable that the reference reads (`chunk-8ztk2q1k.js`), and a terminal that does not set it.
- A window size smaller than the layout needs.

## Scope

Owns: certification/wt-harness.
Touches shared: none.
Out of scope: running the cases and starting the reference build (ticket 08), further platforms (R24), and a harness for the stock comparator's recordings (the rules of `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` bind those).

## Hints (may be stale)

The reference evidence is `chunk-8ztk2q1k.js`. The measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder apply. Every run uses the quiet-run setup (`quiet-run.ps1` with the window guard, few runs at once), because a visible window that takes the focus can send keys to the owner's own programs.

## Open questions

None. The ticket is cancelled, and the question how a run may show a window is answered: no program drives the window (product-parity/D51).
