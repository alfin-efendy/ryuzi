---
id: f02-terminal-interaction/39
type: story
title: "The screen diagnostic variables log frame timing and record the terminal"
status: ready-for-agent
blocked_by: []
covers: [R66]
areas: [terminal/diagnostics]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: The screen diagnostic variables log frame timing and record the terminal

## Outcome

The screen diagnostic variables log frame timing, flash repaints, record the terminal and exit after the first frame. Demo path: Set each diagnostic variable and read what is logged or drawn.

## Why

R66 is unmeasured: nothing records the screen diagnostics, and Ryuzi has none. By static reading, the reference reads four of the five variables and no code reads `CLAUDE_CODE_TERMINAL_RECORDING`, so its recording is expected to show no effect. Spec: f02-terminal-interaction R66.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R66 is recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. The cases are one launch for each of `CLAUDE_CODE_FRAME_TIMING_LOG` (with `CLAUDE_CODE_FRAME_TIMING_SAMPLE_EVERY` unset, 1 and 3), `CLAUDE_CODE_DEBUG_REPAINTS`, `CLAUDE_CODE_EXIT_AFTER_FIRST_RENDER` and `CLAUDE_CODE_TERMINAL_RECORDING`, each over a launch and two Turns. Where a variable names a file, the file lies under the run's folder. Each case records the rows with their styles, the exit code, the exit time, and the files that appear in the profile and the working folder, with their lines for a log. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `RYUZI_FRAME_TIMING_LOG` names a file (ADR 0004 maps the comparator's `CLAUDE_CODE_` names to `RYUZI_`; Ryuzi never reads the `CLAUDE_CODE_` names), then Ryuzi appends one line for each frame, as AC1's recording shows, each a JSON object with the members the recording lists, and with `RYUZI_FRAME_TIMING_SAMPLE_EVERY` set to N the extra members that the recording shows on every N-th line. Verify: a test at the AS4 seam reads the file after exit and compares the line count, the member names and the types of the values with the recording, not the values.
- [ ] AC3 Given `RYUZI_EXIT_AFTER_FIRST_RENDER` is set, then Ryuzi draws its first frame and exits with the exit code and the rows that the recording shows. Verify: a test at the AS2 seam compares the rows, the exit code and the requests the recording lists.
- [ ] AC4 Given `RYUZI_DEBUG_REPAINTS` or `RYUZI_TERMINAL_RECORDING` is set, then Ryuzi does what AC1's recording shows for it, and where the recording shows no effect, Ryuzi has none. Verify: a test at the AS2 seam compares the rows and styles of the recording at 120x40.
- [ ] AC5 The ledger row of R66 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The log file and the other files these variables write are observed at AS4, through the profile and working folder after exit. Times and sizes in the log are compared by their type, not by value.

## Scope

Owns: terminal/diagnostics.
Touches shared: none.
Out of scope: the rows of other tickets of this set; the other diagnostic variables of the reference (`CLAUDE_CODE_PERFETTO_TRACE` and its neighbours), which the surface list does not give to F02; how the flash of a repaint and the phases of a frame are matched to the comparator's renderer, which waits for the owner's answer given with this ticket's report.

## Hints (may be stale)

By static reading, `CLAUDE_CODE_FRAME_TIMING_LOG` is opened for append in `chunk-tjy9h1te.js` and each frame writes one line with `total`, `at` and the frame's phases, and with the sample variable set every N-th line also `rss` and `cpu`; `CLAUDE_CODE_DEBUG_REPAINTS` is a flag of the renderer's root node in `chunk-jejvrp4j.js`; `CLAUDE_CODE_EXIT_AFTER_FIRST_RENDER` also skips the start-up prefetches in `chunk-8wnzpmd9.js`. No chunk of the build reads `CLAUDE_CODE_TERMINAL_RECORDING` except the list of names in `chunk-gw03y702.js`.

## Open questions

None.
