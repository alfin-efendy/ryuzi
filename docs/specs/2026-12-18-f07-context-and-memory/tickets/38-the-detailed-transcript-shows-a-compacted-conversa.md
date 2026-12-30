---
id: f07-context-and-memory/38
type: story
title: "The detailed transcript shows a compacted conversation as recorded"
status: ready-for-agent
blocked_by: [35]
covers: [R35]
areas: [compaction/detail]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: The detailed transcript shows a compacted conversation as recorded

## Outcome

Ctrl+O after `/compact` shows the summary as the reference shows it in the same renderer. Demo path: finish two Turns, run `/compact`, press Ctrl+O and read the summary, then press Ctrl+O again and get the short screen back.

## Why

The `/compact` result says `ctrl+o to see full summary`, and only the flat screen of `tests/fixtures/terminal/screen-reader-details-120x40.json` records what then appears: the label `Compact summary` and the summary, with no earlier Turn. `compact-120x40.json` leaves Ctrl+O out. Ryuzi's decorated screens draw the summary's text without a label. Spec: [f07-context-and-memory R35](../spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- The detailed transcript and its footer (existing, F02).
- The banner entry and the replacement of the compacted entries (from 35).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, in fullscreen and in the classic renderer, when two Turns finish, `/compact` runs, Ctrl+O opens the detailed transcript, Ctrl+E is pressed and Ctrl+O closes it, then the whole screen and the scrollback after each key are recorded, and in fullscreen also the rows reached by scrolling up. Verify: the new fixture tests/fixtures/context/compact-detail-120x40.json exists, names the renderer of each case, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs its cases, then the detailed rows match: the place and style of the label, the indent and wrap of the summary, which earlier Turns are shown, and the footer. Verify: a new AS2 test in `apps/cli/tests/terminal_compaction.rs` compares each case, with the summary scripted to one text on both sides.
- [ ] AC3 Given the detailed transcript is open, when Ctrl+O is pressed again, then the short rows of before return, with no second banner and no row printed twice in the classic renderer. Verify: the test of AC2 compares the last step.
- [ ] AC4 Given `--ax-screen-reader`, when Ctrl+O is pressed after `/compact`, then the flat rows stay as recorded. Verify: `a_summary_and_a_validation_error_are_read_only_where_recorded` in `apps/cli/tests/terminal_screen_reader.rs` stays green.
- [ ] AC5 The ledger row of R35 cites the new tests and fixture and names ticket 37 if that is still open; otherwise its state is `delivered`. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec at 120x40 against the loopback Provider.

- Changed: `apps/cli/tests/terminal_compaction.rs` and the unit test `classic_shows_a_compacted_summary_only_in_detail_view` in `apps/cli/src/adapters/input/tui/tests.rs`.
- Must stay green: `terminal_screen_reader`, `terminal_default_renderer`, `terminal_shell`, and the unit tests of `apps/cli/src/adapters/input/tui/tests/reply_links.rs`, which lay out a summary.

## Edge cases to pin

- The recording wins over this ticket. By source (chunk-d6s07s7y.js) the label is `Compact summary` in bold; where fullscreen puts it among the kept Turns is not known.
- A rewind summary has its own label, `Summarized conversation`. Its rows are recorded and must not change.
- A link in the summary keeps its target when the text wraps.
- `/export` leaves the summary out today, and this ticket does not change that.

## Scope

Owns: compaction/detail.
Touches shared: the drawing of transcript entries.
Out of scope: the short screen after `/compact` (35), a reopened Session (37), and a detailed transcript of more than 30 messages, which F02 owns.

## Hints (may be stale)

The function that changes most is `Entry::laid` in `apps/cli/src/adapters/input/tui/view.rs`, whose `Entry::Summary` arm wraps the text with no label or indent. The classic screen skips `Entry::Summary` when it prints entries (`draw_with` in `shell.rs`) and draws it only in the detailed frame. The flat label is in `entry_lines` of `reader.rs`.

## Open questions

None.
