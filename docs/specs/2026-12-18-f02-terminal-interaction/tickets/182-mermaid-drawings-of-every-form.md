---
id: f02-terminal-interaction/182
type: story
title: "Mermaid flowcharts and sequence diagrams of every form are compared"
status: ready-for-agent
blocked_by: []
covers: [R84, R85]
areas: [reply/mermaid-forms]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 182: Mermaid flowcharts and sequence diagrams of every form are compared

## Outcome

A flowchart in each direction and a sequence diagram with each kind of statement draw as the reference draws them, not only the ones that were recorded so far. Demo path: ask for a `flowchart TD` with a branch, a join and a dotted return, and compare the drawing with the recording.

## Why

The recording of 2026-12-21 holds 15 replies with a drawing. Everything else that R84 and R85 draw follows the trace of chunk-916hpqcv.js and is proved by unit tests that share its reading: branches in TD, BT and RL, crossings, returns in three directions, labels and strokes in other layouts, notes at one side, branch rules, and labels wider than the participants. Spec: f02-terminal-interaction R84, R85.

## Interfaces

Consumes (exists at this ticket's base):
- Ryuzi's two Mermaid drawings and the replay of `tests/fixtures/terminal/mermaid-fences-120x40.json` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the switch seeded as that fixture's `conditions` say, in fullscreen and classic, when replies hold these flowcharts, then their cells are recorded: a split and a join in TD, BT and RL, links that cross, a link across three ranks, each stroke with and without a head, labelled and headless returns in TD, LR and RL, two returns, a self link, the eight shapes, labels of two lines and with wide characters, sets joined by `&`, and groups that are named, empty, repeated and shared by a link. Verify: the new fixture tests/fixtures/terminal/mermaid-flowcharts-120x40.json exists, names the reference build, and `make docs-check` accepts it. Where 2.1.358 draws nothing with the seed, the fixture says so and the same cases are recorded on 2.1.337, because the changelog touches nothing of them (ADR 0103).
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the same way, when replies hold these sequence diagrams, then their cells are recorded: notes left and right of a participant and over one, a self message of the last participant, `alt` with `else`, `opt`, `par` with `and`, `critical` with `option`, frames in frames, a frame label and a note wider than the participants, `autonumber` in the middle, activations, each of the eight message operators in both directions, and names of very different widths. Verify: the new fixture tests/fixtures/terminal/mermaid-sequences-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given each flowchart, then the drawn cells equal the recording in both renderers, or the fence keeps its source where the reference keeps it. Verify: a test at the terminal seam replays the fixture.
- [ ] AC4 Given each sequence diagram, then the same holds. Verify: a test at the terminal seam replays the fixture.
- [ ] AC5 Given a unit test of the trace that a recording contradicts, then the test takes the recorded cells. Verify: the pull request lists each changed unit test with its case, or says that none changed.
- [ ] AC6 The next request carries each reply as the Model wrote it, and the cases of `tests/fixtures/terminal/mermaid-fences-120x40.json` still pass. Verify: the same test reads the mock's log, and the existing tests pass.
- [ ] AC7 The ledger rows of R84 and R85 have the state `delivered` with the fixtures and tests. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A chart that fits the columns in TD and not in LR.
- A label with a backtick, and one with a control character.

## Scope

Owns: reply/mermaid-forms.
Touches shared: the two drawings under `apps/cli/src/adapters/input/tui/mermaid`.
Out of scope: the limits, unfinished fences and the resize (183), and other kinds of diagram, which stay source (R83).

## Open questions

None.
