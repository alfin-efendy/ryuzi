---
id: f07-context-and-memory/36
type: story
title: "An automatic compaction leaves the recorded screen"
status: ready-for-agent
blocked_by: [35]
covers: [R37]
areas: [compaction/automatic-screen]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: An automatic compaction leaves the recorded screen

## Outcome

When the conversation compacts itself, the screen afterwards is the one the reference leaves in the same renderer. Demo path: lower the automatic window, finish two Turns in the classic renderer, send a third prompt and compare what stands above it with the recording.

## Why

The interactive cases of `tests/fixtures/context/auto-compact-print.json` hold only the last 13 rows of the screen, name no renderer, and send a prompt so long that the place of a banner is out of view. Ryuzi's automatic path keeps every Turn and draws nothing in every renderer, and no recording says whether that is right. Spec: [f07-context-and-memory R37](../spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- Automatic compaction and its settings (existing).
- The banner entry and the replacement of the compacted entries (from 35).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, in fullscreen, in the classic renderer and with `--ax-screen-reader`, when two Turns finish with a reported `usage` that fills the window and a one-line third prompt starts an automatic compaction, then the whole screen and the scrollback are recorded while the summary runs, after the third reply and after a fourth Turn. Verify: the new fixture tests/fixtures/context/auto-compact-screen-120x40.json exists, names the renderer of each case, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs its cases, then the settled rows match in each renderer: which Turns stay, whether the banner and the saved-file line are drawn, and that the pending prompt appears once. Verify: a new AS2 test in `apps/cli/tests/terminal_compaction.rs` compares each case.
- [ ] AC3 Given a compaction that starts after a tool round inside a Turn, when it finishes, then the running Turn's prompt and rows are shown as recorded in each renderer. Verify: the fixture of AC1 holds this case and the test of AC2 compares it.
- [ ] AC4 Given an automatic summary that fails, when the pending prompt goes on, then every earlier Turn stays and no banner is drawn. Verify: `a_failed_automatic_compaction_shows_no_notice` in `apps/cli/src/adapters/input/tui/tests.rs` also checks the entries in the classic renderer.
- [ ] AC5 The ledger row of R37 cites the new tests and fixture for the screen. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec at 120x40 against the loopback Provider, whose scripted replies report the `usage` that fills the window.

- Changed: `apps/cli/tests/terminal_compaction.rs`, and the `auto_compact_*` unit tests in `apps/cli/src/adapters/input/tui/tests.rs` where the entries change.
- Must stay green: `automatic_compaction_precedes_the_next_shell_request`, the `auto_compact_print_*` tests of `apps/cli/tests/print.rs`, `terminal_screen_reader`, and the unit tests in `apps/cli/src/adapters/input/tui/tests/scheduled.rs`.

## Edge cases to pin

- The recording wins over this ticket. By source (chunk-7efwbsvy.js) a live automatic boundary takes the same path as `/compact`, so fullscreen would keep the Turns and classic would replace them, but nothing recorded proves it.
- The reference's source also has a row `Compacted · N messages summarized …` for automatic boundaries, behind a flag. Build it only if AC1 shows it with the reference's defaults.
- A scheduled prompt can also start the compaction; it takes the same screen as a typed one.

## Scope

Owns: compaction/automatic-screen.
Touches shared: the shell's transcript entries.
Out of scope: when a summary runs and what it sends (24, 25), the percent notice (34), the retry after a refusal (33), and an idle compaction (26).

## Hints (may be stale)

The function that changes most is the automatic branch of `Conversation::poll_operation` in `apps/cli/src/adapters/input/tui/conversation.rs`, which pushes `Entry::Summary` and then sends the waiting prompt. Where AC1 shows what Ryuzi already draws, only the test is added.

## Open questions

None.
