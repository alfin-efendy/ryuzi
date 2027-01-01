---
id: f02-terminal-interaction/179
type: story
title: "Deleted text comes back, and a click moves the cursor, in every state of the composer"
status: ready-for-agent
blocked_by: []
covers: [R41, R81]
areas: [composer/deleted-text-and-clicks]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 179: Deleted text comes back, and a click moves the cursor, in every state of the composer

## Outcome

Alt+Y after Ctrl+Y goes through the texts that were deleted before, and a click moves the cursor also in shell mode, in Vim, during a Turn and beside a chip. Demo path: delete a word with Ctrl+W, move, delete another, press Ctrl+Y and then Alt+Y. The older word stands in place of the newer one.

## Why

R41 and R81 were recorded in fullscreen at 120x40 with a plain draft. Ryuzi keeps the newest deleted text only (`apps/cli/src/adapters/input/tui/composer/kill_ring.rs`), and the reference keeps a ring: Alt+Y dispatches `yankPop` and puts the next older text in the same place, as long as no other key came between (chunk-vd2jpngb.js, chunk-ph6xccwn.js). The reference also shows `Tip: ctrl+s to stash` when a draft that held 20 or more characters was deleted down to 5 or fewer, but not in one step, until the stash was used for the first time (chunk-7efwbsvy.js, `stash-hint`). Ryuzi has no such tip. Spec: f02-terminal-interaction R41, R81.

## Interfaces

Consumes (exists at this ticket's base):
- The kill buffer, the stash and the clicks in the draft (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen, in the classic renderer and at 80x24, when texts are deleted with Ctrl+K, Ctrl+W, Ctrl+U and Alt+D and brought back with Ctrl+Y and with Alt+Y once, as often as texts are kept, one time more, after a typed letter and without a Ctrl+Y before it, with Vim on also during a Turn and with `P` and a yanked line, and when a draft of 25 characters is deleted to 5 by Backspace, by Ctrl+W and by one Ctrl+U, in a new profile and after the first Ctrl+S, then the draft, the cursor and the notices after each key are recorded. Verify: the new fixture tests/fixtures/terminal/composer-older-deleted-texts-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the draft is clicked with the command menu and the @ list open, while a Turn runs, in shell mode, on a paste chip and an image chip, in VISUAL and VISUAL LINE, behind the panel of `/help` and a permission prompt, in the same write as a click on a result, and at 80x24, then the cursor, the selection, the open list and the place of the next typed letter are recorded. Verify: the new fixture tests/fixtures/terminal/draft-clicks-states-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given each case of the first fixture, then the draft and the cursor equal the recording, in both renderers and sizes. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given Alt+Y after Ctrl+Y, then the older text replaces the newer one, its paste chips stand for their pastes again, one Ctrl+_ undoes what the recording shows, and the submitted prompt is the drawn one. Verify: the same test reads the mock's log.
- [ ] AC5 Given a long draft that is deleted by hand, then the tip shows at the recorded moment and place and for the recorded time, and not again once the stash was used. Verify: the same test, and one with a controlled clock.
- [ ] AC6 Given each click of the second fixture, then the cursor, the mode and the lists are as recorded, and no click sends, answers or runs anything. Verify: a test at the terminal seam compares the fixture.
- [ ] AC7 The ledger rows of R41 and R81 have the state `delivered` with the fixtures and tests. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- Alt+Y where the terminal sends Escape and `y` in two reads (R56).

## Scope

Owns: composer/deleted-text-and-clicks.
Touches shared: the composer's keys and the mouse dispatch, which 148 also changes, and the profile's state file (whether the stash was used).
Out of scope: the offer of a newer Model that takes Ctrl+Y (D36), selecting with Shift (148), and the stash itself (146).

## Open questions

None.
