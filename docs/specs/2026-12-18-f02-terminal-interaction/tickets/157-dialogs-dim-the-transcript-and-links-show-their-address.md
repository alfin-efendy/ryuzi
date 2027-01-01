---
id: f02-terminal-interaction/157
type: story
title: "An open dialog dims the transcript, and a link shows its address under the pointer"
status: ready-for-agent
blocked_by: []
covers: [R88, R89]
areas: [screen/overlays]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 157: An open dialog dims the transcript, and a link shows its address under the pointer

## Outcome

In fullscreen, `/model` stands over a dimmed transcript, and a pointer that rests on a link shows where the link goes. Demo path: ask for a reply with `[docs](https://example.test/a)`, rest the pointer on `docs`, and read the address. Then open `/model`.

## Why

Two entries of the changelog add this. 2.1.353: "Changed dialogs such as `/model` to dim the transcript in fullscreen ... set `CLAUDE_CODE_DIM_BEHIND_DIALOGS=0` to turn this off", and "Added tooltips that show a link's address on hover in fullscreen". Both entries leave out third-party Providers. Ryuzi has both for every Provider (ADR 0106, D34). Spec: f02-terminal-interaction R88, R89.

## Interfaces

Consumes (exists at this ticket's base):
- The frame with its panel, the pointer's motion reports, and the link of a screen cell (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen on the vendor's own Provider through the loopback mock, when `/model`, `/theme`, `/help`, a permission prompt, a question, the command menu and the @ list are open over a reply with coloured code and a diff, at true colour, 256 colours and without colour, with `CLAUDE_CODE_DIM_BEHIND_DIALOGS` unset, at `1` (which may turn it on where the reference takes the mock for a third party) and at `0`, then the cells behind and in the dialog are recorded. When the pointer rests on a named link, a bare address, a wrapped address, a link at the right edge and on the top and bottom row, moves off it, and a key is pressed, then the tooltip's cells, its place, the time until it shows and when it goes are recorded. Verify: the new fixture tests/fixtures/terminal/dim-and-tooltips-120x40.json exists, names the reference build, and `make docs-check` accepts it. If the reference shows one of the two in no case, the fixture says so, and that half is built from the changelog, as ADR 0106 asks: behind a dialog each cell of the transcript keeps its colours and gets the dim attribute, and the address stands in one dim row above the link's row, or below it on the top row, once the pointer has rested for 500 ms, until it moves off or a key is pressed.
- [ ] AC2 Given each dialog, then the transcript's cells have the recorded styles, or those of AC1's last sentence, the dialog's own have theirs, and the transcript looks as before once it closes. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `RYUZI_DIM_BEHIND_DIALOGS=0`, then nothing is dimmed. Verify: the same test.
- [ ] AC4 Given the pointer on a link, then the tooltip shows the whole address or its recorded cut at the recorded place and time, covers no cell that a click needs, and goes as recorded or as AC1 says. A copy does not hold it. Verify: a test at the terminal seam and one with a controlled clock.
- [ ] AC5 The address is the one that a click opens, control characters are written out, and an address that differs from its label is shown as it is. Verify: a test with a label that looks like another address.
- [ ] AC6 With the mouse turned off, in the classic renderer and in screen-reader mode nothing of this is drawn. On a Provider other than Anthropic both are. Verify: a test for each.
- [ ] AC7 The ledger rows of R88 and R89 have the state `delivered` with the fixture and tests, or `partial` with a gap that says which half follows the changelog and not a recording. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/overlays.
Touches shared: the frame.
Out of scope: the hand pointer (163) and what a click opens (R22).

## Open questions

None.
