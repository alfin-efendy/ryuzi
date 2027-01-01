---
id: f15-distribution-and-support/14
type: story
title: "What the reference draws is compared on both console hosts"
status: ready-for-agent
blocked_by: [10]
covers: [R23]
areas: [certification/drawing]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: What the reference draws is compared on both console hosts

## Outcome

Wide characters, colours, narrow and resized windows, scrollback and the screen after an exit are recorded from the reference on the console host that Windows Terminal brings, beside the inbox host, and Ryuzi draws as the reference does on both. Demo path: run the tests of this ticket with and without `CONPTY_DLL`.

## Why

That host keeps the cells in another way than the inbox host (ADR 0001, as amended on 2027-01-01). How many cells it gives an emoji sequence or a combining character, and what it draws again after a resize, can differ, though the program writes the same. Nothing has measured it. Spec: f15-distribution-and-support R23, D16 of `../spec.md`.

## Interfaces

Consumes (exists at this ticket's base):
- `the lane on the console host of Windows Terminal`: one command that runs chosen AS2 tests of `apps/cli/tests/` on that host. (from 10)
- `CONPTY_DLL=<path to conpty.dll>`, a variable of `tools/conpty-capture`. (from 10)
- The fixtures of the inbox host and the tests that compare them (existing).

Produces (exact, because 08 builds on it):
- `the cases in which the reference's drawing differs between the two hosts`

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358, when the cases of these fixtures under `tests/fixtures/terminal/` run once on each host, then the two runs are compared step by step, by the rows, the wide cells, the cursor, the styles and the scrollback: `terminal-glyphs.json`, `emoji-sequences-draft-transcript-header-120x40.json`, `header-combining-footer-row-120x40.json`, `header-wide-and-space-paths-120x40.json`, `editor-hint-graphemes-120x40.json`, `control-characters-120x40.json`, `reply-wrap-and-markdown.json`, `table-cell-wraps-120x40.json`, `wrapped-rows-120x40.json`, `colour-levels-120x40.json`, `composer-narrow-widths.json`, `widths-below-40.json`, `resize-with-draft.json`, `classic-stream-and-esc-120x40.json`, `slow-classic-reply-120x40.json`, `exit-paths.json` and `forced-kill-mid-frame.json`. The result is the new fixture tests/fixtures/terminal/wt-host-drawing-120x40.json. It has one entry for each case: the name, `equal`, or the steps that differ with both observations. Verify: manual: the fixture exists and names the build and both hosts, `make docs-check` accepts it, and the pull request names the recording steps.
- [ ] AC2 Given the other fixture folders that terminal tests compare (`access`, `authorization`, `background`, `context`, `discovery`, `extensions`, `protocols`, `selection`, `sessions` and `settings`), when one terminal case of each runs on both hosts, then the fixture holds its result in the same form. Where such a case differs, a second case of that folder is run as well. Verify: the fixture has at least one entry for each folder.
- [ ] AC3 Given a case that is equal on both hosts, when Ryuzi's tests of its fixture run on the console host of Windows Terminal, then they pass. Verify: the command of the lane with these tests.
- [ ] AC4 Given a case that differs, then a test runs Ryuzi on that host and compares it with the observation of that host. Verify: a test for each such case, which the lane runs.
- [ ] AC5 Given the classic renderer with more rows than the window has, when the program ends, then the scrollback and the screen after the exit hold what the fixture holds for that host, and the shell's prompt stands on the recorded row. Verify: a test compares the transcript of the main screen.
- [ ] AC6 The gap of R23 in `ledger.md` no longer names the drawing, and the row names the new fixture and the tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on both console hosts. The reference is started only by the harness of the owner's probe folder, whose rules `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` holds: loopback alone, no sign-in, no window.

## Edge cases to pin

- The screen model of `tools/conpty-capture` counts the cells itself, in the same way for both hosts. What only the host's own buffer shows, such as the rows after a resize that the program does not draw again, can look equal there. The fixture names these cases, and the checklist of 15 has a step for them.
- A difference between 2.1.337, which made most fixtures, and 2.1.358 is no difference between the hosts. Both runs of a case are made on 2.1.358 for this reason.
- A spinner or a clock between two steps differs by chance. The comparison leaves out the cells that the fixture's `normalizations` name.

## Scope

Owns: certification/drawing.
Touches shared: the renderers (F02) where Ryuzi is wrong on that host.
Out of scope: keys, pastes and the mouse (13), the other tests (08), and the font and the colours of the window (15).

## Hints (may be stale)

- The harness starts the capture tool that lies in its own `tools` folder and hands its environment on. So a copy of the harness gets the tool as ticket 10 left it, and `CONPTY_DLL` in the environment of the Python process chooses the host. No file of the harness changes.
- The cases of a fixture stand in the probe folder of the ticket that recorded it. Where the folder is gone, the fixture's `conditions` and `steps` say how to write the case again.
- A case that needs a shell runs outside the command sandbox, as the header says.

## Open questions

None.
