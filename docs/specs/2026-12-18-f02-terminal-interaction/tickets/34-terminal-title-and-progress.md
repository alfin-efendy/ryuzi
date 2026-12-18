---
id: f02-terminal-interaction/34
type: story
title: "The terminal title follows the Session and a progress bar is written"
status: ready-for-agent
blocked_by: []
covers: [R32, R33]
areas: [terminal/title-and-progress]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The terminal title follows the Session and a progress bar is written

## Outcome

The terminal title shows the product and the Session's topic, follows `/rename` when `terminalTitleFromRename` allows, is cleared at exit and is left alone when the title variable turns it off. `terminalProgressBarEnabled` writes OSC 9;4 progress sequences during long operations. Demo path: Rename the Session and read the title, set `RYUZI_DISABLE_TERMINAL_TITLE` and see no title written, and run a long Turn in a terminal that shows progress.

## Why

R32 is partly delivered: the title is `✳ <product>` at launch, `✳ <topic>` once the Session has a title or a `/rename` name, and empty at exit (`apps/cli/src/adapters/input/tui/shell.rs`, `apps/cli/src/adapters/input/tui/terminal/reading.rs`; `tests/fixtures/sessions/title-reply-json-120x40.json` records the topic title). What is missing is `terminalTitleFromRename` and the title variable. R33 is unmeasured: nothing records the progress sequences, and Ryuzi writes none. Spec: f02-terminal-interaction R32, R33.

## Interfaces

Consumes (exists at this ticket's base):
- The title writes of the shell and the Session title that `/rename` and the generated title set (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R32 and R33 is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. For R32 the cases are: `/rename` with `terminalTitleFromRename` unset, `true` and `false`; and a launch, a Turn and an exit with `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` set. For R33 the cases are: a held Turn with `terminalProgressBarEnabled` unset, `true` and `false`, in a terminal that the case names through `TERM_PROGRAM`, `TERM_PROGRAM_VERSION` and `WT_SESSION`, with the harness's own `WT_SESSION` set to an empty value. Each case records the title changes and the OSC strings of the step events, not only the rows. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `/rename <name>`, then the title follows the Session's name as AC1's recording shows when `terminalTitleFromRename` is unset or `true`, and stays as it was when it is `false`. Given `RYUZI_DISABLE_TERMINAL_TITLE` is set (ADR 0004 names the comparator's `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` so; Ryuzi never reads the `CLAUDE_CODE_` name), then Ryuzi writes no title at launch, on a topic or rename change, or at exit, as the recording shows. Verify: a test at the AS2 seam compares the title changes of AC1's recordings at 120x40.
- [ ] AC3 Given a terminal that AC1's recording shows writes progress, when a Turn runs, then Ryuzi writes the OSC 9;4 sequences in the order and states of the recording, and clears them when the Turn ends. Given `terminalProgressBarEnabled` is `false`, or a terminal that the recording shows writes none, then Ryuzi writes none. Verify: a test at the AS2 seam compares the OSC strings of AC1's recordings.
- [ ] AC4 The ledger rows of R32 and R33 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Title changes and OSC strings come from the capture's `events.jsonl`, not from the cells. Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/title-and-progress.
Touches shared: none.
Out of scope: the rows of other tickets of this set; how a Session's title is generated and named (F06); the terminal identity of R64 (37), which this ticket does not consume: AC1's recording names the variables the progress writer reads.

## Hints (may be stale)

By static reading of `chunk-h49vmghb.js` (function `BVe`), the reference writes progress only when stdout is a terminal, `WT_SESSION` is empty, and either a ConEmu variable (`ConEmuANSI`, `ConEmuPID`, `ConEmuTask`) is set, or `TERM_PROGRAM` is `ghostty` with `TERM_PROGRAM_VERSION` 1.2.0 or later, or `iTerm.app` with 3.6.6 or later. `terminalProgressBarEnabled` defaults to true (`chunk-48dbct1s.js`), and in a ghostty terminal the sequence is written again every 5000 ms (`chunk-95501bc6.js`). AC1's recording decides each of these. The harness sets `WT_SESSION` in every interactive run, so without that override a recording shows no progress.

## Open questions

None.
