---
id: f02-terminal-interaction/176
type: story
title: "Every tool's rows are compared in the verbose, detailed and wrapped views"
status: ready-for-agent
blocked_by: []
covers: [R15, R16]
areas: [transcript/verbose-and-wrapped-calls]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 176: Every tool's rows are compared in the verbose, detailed and wrapped views

## Outcome

With `verbose` on, in the detailed transcript and on a screen of 80 columns, the rows of every tool equal the reference's, also where a call is wider than the screen. Demo path: set `verbose` to true, let the Model search with Grep for a pattern of 200 characters, and compare the rows with the recording.

## Why

The gaps of R15 and R16 end in rows that only follow the source (chunk-95501bc6.js `expandRows`, chunk-d6s07s7y.js `G_` and `aR`, chunk-da1c6w77.js `x`). `tests/fixtures/terminal/wrapped-rows-120x40.json` holds wrapped calls of Bash and Read alone, and `tests/fixtures/terminal/detailed-transcript-120x40.json` holds the verbose view of Read and Bash at 120x40. A person who turns `verbose` on meets these rows in every Turn. Spec: f02-terminal-interaction R15, R16.

## Interfaces

Consumes (exists at this ticket's base):
- The call rows, their wraps and the three values of `viewMode` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with `verbose` true and false and with `viewMode` `verbose`, in fullscreen and classic, when the Model makes a short call and one wider than the screen with each of Bash, Read, Write, Edit, Grep, Glob, WebFetch on the loopback, Agent, Skill, TaskCreate and a tool of a tool server, a Bash call with a command of three lines and one of 400 characters, and a Read that loads a memory file, and when Ctrl+O is pressed after each, then the rows, their wraps and their styles are recorded. Verify: the new fixture tests/fixtures/terminal/verbose-tool-rows-120x40.json exists, names the reference build, and `make docs-check` accepts it. A case that starts a shell is marked as the header asks.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 80x24, when Read, Bash, Edit, Grep and Agent are called in the default, the verbose and the detailed view, and with `--ax-screen-reader` when a Bash command has three lines and 400 characters in the same three views, then the rows are recorded. Verify: the new fixture tests/fixtures/terminal/verbose-tool-rows-80x24.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given each case of both fixtures, then Ryuzi's rows break at the recorded word, start in the recorded column and show the recorded part of the result. Verify: a test at the terminal seam compares the fixtures in both renderers. A tool's own name and text are Ryuzi's where an ADR says so, and are set aside by name.
- [ ] AC4 Given `--ax-screen-reader`, then a long command is cut and is whole where the recording shows it, and each line of a command is a line of its own. Verify: a test at the terminal seam compares the cases of that mode.
- [ ] AC5 Given `verbose` changed in the settings during a Session, then the rows that are already drawn change or stay as recorded. Verify: the same test, one case of the first fixture.
- [ ] AC6 The ledger rows of R15 and R16 have the state `delivered` with the fixtures and tests, or `partial` with exactly the cases that the harness could not make. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A call in a group that is opened with a click, in the verbose view.
- A tool whose result is an error, wider than the screen.
- A path with wide characters that wraps in the call row.

## Scope

Owns: transcript/verbose-and-wrapped-calls.
Touches shared: the transcript's rows in `view.rs`.
Out of scope: the rows of a diff (169), refused calls and groups (168), dialogs in small windows (173) and the focus view (167).

## Open questions

None.
