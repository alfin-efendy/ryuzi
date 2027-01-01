---
id: f02-terminal-interaction/183
type: story
title: "A Mermaid fence at a limit, while it streams in and after a resize is compared"
status: ready-for-agent
blocked_by: []
covers: [R83, R86]
areas: [reply/mermaid-limits]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 183: A Mermaid fence at a limit, while it streams in and after a resize is compared

## Outcome

A fence that is not finished, too large or too wide shows its source, and a drawing follows the window. Demo path: show a drawing at 120 columns, make the window 80 columns wide and back, and compare each screen with the recording.

## Why

Each limit of R83 and R86 is a traced unit case, and the only recorded resize came before the first prompt. Nothing records what a reply shows while a fence streams in, which every user sees first. The risk is medium, because a wrong answer there makes the reply jump while it is read. Spec: f02-terminal-interaction R83, R86.

## Interfaces

Consumes (exists at this ticket's base):
- The scan of a reply for fences, its limits and its cache (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the switch seeded as the `conditions` of `tests/fixtures/terminal/mermaid-fences-120x40.json` say, in fullscreen and classic, when a reply holds a fence that is never closed, one that a shorter mark closes, one after four spaces, a body of 20,000 and of 20,001 UTF-16 units, a drawing of 300 and of 301 rows, drawings that take the reply just past 60,000 units, a flowchart of 200 and of 201 nodes, 50 and 51 participants, and a sequence diagram one cell wider than its columns, then what is drawn is recorded. Verify: the new fixture tests/fixtures/terminal/mermaid-limits-120x40.json exists, names the reference build, and `make docs-check` accepts it. Where 2.1.358 draws nothing with the seed, the fixture says so and the same cases are recorded on 2.1.337 (ADR 0103).
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the same way, when a reply with a flowchart streams in ten parts, half a second apart, with a pause inside the fence and a second fence behind it, when the window goes from 120 to 80 columns and back while a drawing shows that fits both, one that fits 120 alone and one that the top of the screen cuts, and when labels hold emoji, combining marks and full-width letters, then the screen after each part and each resize is recorded. Verify: the new fixture tests/fixtures/terminal/mermaid-streaming-and-resize-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given each limit, then the fence is drawn or keeps its whole source on the recorded side of it, with no error row. Verify: a test at the terminal seam replays the fixture. A case too long for one screen is compared by its visible part.
- [ ] AC4 Given a reply that streams in, then the screen after each part equals the recording, and the finished reply equals the one that came at once. Verify: the same test with held parts.
- [ ] AC5 Given a resize, then a drawing that no longer fits becomes its source and comes back as recorded, in fullscreen by drawing again and in the classic renderer as recorded for the printed rows. Verify: a test at the terminal seam for both renderers.
- [ ] AC6 Given the labels with characters of other widths, then the drawing's columns are the recorded ones. Verify: the same test.
- [ ] AC7 The ledger rows of R83 and R86 have the state `delivered` with the fixtures and tests. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- An interrupt while the fence streams in: the part that came stays source.

## Scope

Owns: reply/mermaid-limits.
Touches shared: the cache of drawn replies and the redraw of a streaming reply.
Out of scope: the forms of the diagrams (182), sideways scrolling of a wide drawing (158), and Windows Terminal (f15/R23).

## Open questions

None.
