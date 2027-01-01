---
id: f02-terminal-interaction/174
type: story
title: "A split mouse report types nothing, Vim parts two scripts, and Ctrl+B works at once"
status: ready-for-agent
blocked_by: []
covers: [R50, R56, R67]
areas: [keys/input-faults]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 174: A split mouse report types nothing, Vim parts two scripts, and Ctrl+B works at once

## Outcome

Three faults of the keyboard input are gone. Demo path: in Vim mode press `w` on `readme説明`. The cursor stops at `説`.

## Why

Three entries of the changelog name faults that Ryuzi's code has. Spec: f02-terminal-interaction R50, R56, R67.

- 2.1.348: "Fixed mouse movement interrupting Claude or typing text like `35;61;29M` into the prompt in fullscreen mode on a slow connection or busy container". In Ryuzi the start of a report that waits longer than 50 ms is read as Escape and its rest as text (`flush` in `apps/cli/src/adapters/input/tui/keys.rs`). The Escape can stop a Turn.
- 2.1.353: "Fixed vim mode treating a Latin word and the Japanese, Chinese or Korean text next to it as one word". Ryuzi's word class takes every letter (`word` in `apps/cli/src/adapters/input/tui/composer/vim/motions.rs`).
- 2.1.339: "Fixed Ctrl+B not moving a command to the background when pressed in the command's first seconds". Ryuzi takes the key for a Bash call only after the row with its hint was drawn (`move_drawn`).

## Interfaces

Consumes (exists at this ticket's base):
- The key parser with its hold, the Vim motions, and the move of a command to the background (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the bytes of a mouse report split at every place behind its first two bytes, with 60 ms and with 2 seconds between the parts, then no Escape is read, no character is typed, and the report counts once or is dropped. Given a split right behind the Escape byte, which cannot be told from the key, then the Escape counts after the hold of today, and the rest (`[<35;61;29M`) is still taken as a report and types nothing. Given a lone Escape and then `[` typed by hand, then both count as today. Verify: a unit test at every split, and a test at the terminal seam with a running Turn, which runs on.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with Vim on, when `w`, `b`, `e`, `dw`, `ciw` and `daw` are used on `readme説明`, `説明readme`, `テスト漢字`, `한국어text` and `naïve`, then the draft and the cursor after each key are recorded. Verify: the new fixture tests/fixtures/terminal/vim-words-of-two-scripts-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given each case, then Ryuzi's draft and cursor equal the recording. Verify: a test at the terminal seam compares the fixture. The word keys without Vim keep their rule.
- [ ] AC4 Given a Bash call that runs `sleep 20` (Ryuzi refuses a first `sleep` of 25 seconds or more until f08-actions-and-tools/02 is done), when Ctrl+B is pressed 100 ms after it started, then the command moves to the background, and the Model gets the recorded text of a move. Given a command that ends before the key, then nothing moves. Verify: a test at the terminal seam.
- [ ] AC5 The ledger rows of R50, R56 and R67 cite the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference. AC1 writes the parts through the console with the given pauses.

## Scope

Owns: keys/input-faults.
Touches shared: none.
Out of scope: fast typing at a menu that reads words as keys (F08).

## Open questions

None.
