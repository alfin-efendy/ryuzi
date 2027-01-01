---
id: f15-distribution-and-support/13
type: story
title: "Keys, pastes and the mouse are the reference's on both console hosts"
status: ready-for-agent
blocked_by: [10]
covers: [R23]
areas: [certification/input]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Keys, pastes and the mouse are the reference's on both console hosts

## Outcome

The reference's answer to keys, pastes and the mouse is recorded on the console host that Windows Terminal brings, beside the one of the inbox host, and Ryuzi answers as the reference does on both. Demo path: run the tests of this ticket with and without `CONPTY_DLL`.

## Why

That host encodes keys in its own way. After a program asks for the kitty protocol it writes Esc as `CSI 27 u`, Ctrl+C as `CSI 99;5 u` and Shift+Tab as `CSI 9;2 u`, where the inbox host writes `1b`, `03` and `CSI Z` (ADR 0083, `openconsole-probe.md` in the owner's probe folder). So the keys of every family reach a program in another form than the one that was compared. Spec: f15-distribution-and-support R23, D16 of `../spec.md`.

## Interfaces

Consumes (exists at this ticket's base):
- `the lane on the console host of Windows Terminal`: one command that runs chosen AS2 tests of `apps/cli/tests/` on that host. (from 10)
- `CONPTY_DLL=<path to conpty.dll>`, a variable of `tools/conpty-capture`. (from 10)
- The fixtures of the inbox host and the tests that compare them (existing).

Produces (exact, because 08 builds on it):
- `the cases in which the reference's keys, pastes or mouse differ between the two hosts`

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358, when the cases of these fixtures under `tests/fixtures/terminal/` run once on each host, then the two runs are compared step by step, by the rows, the cursor, the styles and what the program left behind: `key-decoding-120x40.json`, `key-chords-120x40.json`, `esc-key-pairs-120x40.json`, `esc-meta-pair-gaps-120x40.json`, `lone-esc-hold-120x40.json`, `ctrlc-window-120x40.json`, `composer-newlines-and-escape-120x40.json`, `composer-word-keys-120x40.json`, `vim-modes-120x40.json`, `paste-placeholder-keys-120x40.json`, `second-paste-expand-120x40.json`, `mouse-selection-120x40.json`, `dialog-option-clicks-120x40.json`, `wheel-scroll-120x40.json`, `right-click-120x40.json` and `window-activation-clicks-120x40.json`. The result is the new fixture tests/fixtures/terminal/wt-host-input-120x40.json. It has one entry for each case: the name, `equal`, or the steps that differ with both observations. Verify: manual: the fixture exists and names the build and both hosts, `make docs-check` accepts it, and the pull request names the recording steps.
- [ ] AC2 Given the same keys six quiet seconds after the last input, when they are pressed again, then the fixture holds this case for Esc, Ctrl+C twice, Ctrl+D, Shift+Tab and Shift+Enter in both renderers, because the reference and Ryuzi then ask for the protocol again. Verify: the fixture has the cases.
- [ ] AC3 Given a case that is equal on both hosts, when Ryuzi's tests of its fixture run on the console host of Windows Terminal, then they pass. Verify: the command of the lane with these tests.
- [ ] AC4 Given a case that differs, then a test runs Ryuzi on that host and compares it with the observation of that host. Verify: a test for each such case, which the lane runs.
- [ ] AC5 Given an attached background Session, when Ctrl+Z, Ctrl+C and Left are pressed on that host, then they act as on the inbox host, or as the reference does there. Verify: a test for each key with the steps of `tests/fixtures/background/attach-120x40.json`.
- [ ] AC6 The gap of R23 in `ledger.md` no longer names keys, pastes and the mouse, and the row names the new fixture and the tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on both console hosts. The reference is started only by the harness of the owner's probe folder, whose rules `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` holds: loopback alone, no sign-in, no window.

## Edge cases to pin

- A difference between 2.1.337, which made most fixtures, and 2.1.358 is no difference between the hosts. Both runs of a case are made on 2.1.358 for this reason.
- A key that the host keeps for itself and the program never sees: the fixture says so.
- A paste with and without bracketed paste, which the host writes around the text.

## Scope

Owns: certification/input.
Touches shared: the key decoder (F02) where Ryuzi is wrong on that host.
Out of scope: what is drawn (14), the other tests (08), the answer to the kitty query in `/terminal-setup` (f02-terminal-interaction/54), and keys that the window of Windows Terminal takes before the console host sees them (15).

## Hints (may be stale)

- The harness starts the capture tool that lies in its own `tools` folder and hands its environment on. So a copy of the harness gets the tool as ticket 10 left it, and `CONPTY_DLL` in the environment of the Python process chooses the host. No file of the harness changes.
- The cases of a fixture stand in the probe folder of the ticket that recorded it. Where the folder is gone, the fixture's `conditions` and `steps` say how to write the case again.
- A case that needs a shell runs outside the command sandbox, as the header says.

## Open questions

None.
