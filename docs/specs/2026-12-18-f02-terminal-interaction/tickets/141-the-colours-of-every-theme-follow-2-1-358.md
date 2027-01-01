---
id: f02-terminal-interaction/141
type: story
title: "Every theme draws the greys, code and diffs of 2.1.358"
status: ready-for-agent
blocked_by: []
covers: [R2, R5, R6]
areas: [screen/palettes]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 141: Every theme draws the greys, code and diffs of 2.1.358

## Outcome

Grey text, the coloured words of the light themes, inline code and the diff in an Edit prompt have the reference's colours in every theme and at every colour level. Demo path: choose the light theme, ask for a reply with inline code and for an Edit, and compare the cells with the fixture.

## Why

The changelog of 2.1.348 says "Improved the contrast of gray text, and of colored words in the light themes", so the delivered palettes differ. 2.1.353 fixed "inline code in replies ignoring a custom theme's `permission` color". The ledger names four older gaps without a ticket: inline code is plain in every palette but the dark one, the diff of an Edit prompt has no colours, level 1 (16 colours) is not built, and the output of a failed `!` command lacks the error colour. Spec: f02-terminal-interaction R2, R5, R6.

## Interfaces

Consumes (exists at this ticket's base):
- The palettes and the colour level (`apps/cli/src/adapters/input/tui/theme.rs`).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the same Session (a prompt, a reply with inline code and a link, a grouped read, an Edit result, an Edit prompt, a warning, an error, a failed `!` command and the `/theme` picker) runs in each built-in theme and in a custom theme based on `light` that sets `permission`, at true colour, at 256 colours, at 16 colours and without colour, then the foreground and background of every named token are recorded. Verify: the new fixture tests/fixtures/terminal/theme-colours-2.1.358-120x40.json exists, names the reference build, and `make docs-check` accepts it. A level that no variable reaches is named in its `coverage`.
- [ ] AC2 Given each theme at true colour and at 256 colours, then the cells of the steps equal the recording. Verify: a test at the terminal seam for each theme.
- [ ] AC3 Given 16 colours, then the cells have the recorded palette entries. Verify: the same test, for the variables that AC1 found.
- [ ] AC4 Given a custom theme on any base that sets `permission`, then inline code has that colour. Verify: a unit test for each base.
- [ ] AC5 The themes of older recordings are compared with the new values, and no fixture is changed: a test that compares a colour of 2.1.337 names the new fixture for it. Verify: `terminal_theme` passes, and the pull request lists the tests whose colours moved.
- [ ] AC6 The ledger rows of R2, R5 and R6 cite the fixture and tests and lose these parts of their gaps. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/palettes.
Touches shared: none.
Out of scope: the syntax colours of code (R4), the colour level under WSL (163), and the bullets of `/stats` (F04).

## Open questions

None.
