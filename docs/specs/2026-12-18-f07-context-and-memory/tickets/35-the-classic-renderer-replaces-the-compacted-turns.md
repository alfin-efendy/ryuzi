---
id: f07-context-and-memory/35
type: story
title: "The classic renderer replaces the compacted Turns with the recorded lines"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [compaction/classic-screen]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: The classic renderer replaces the compacted Turns with the recorded lines

## Outcome

After `/compact` in the classic renderer, the screen shows where the conversation now starts instead of Turns that are no longer sent. Demo path: start the shell with `--ax-screen-reader`, finish one Turn, run `/compact` and read `Conversation compacted (ctrl+o for the summary)` and the saved-file line where the Turn stood.

## Why

Ryuzi keeps every earlier Turn on the screen in every renderer. That is what the reference does in fullscreen (`tests/fixtures/context/compact-120x40.json`), but not in the classic renderer: `tests/fixtures/terminal/screen-reader-details-120x40.json`, launch `compact`, shows the earlier Turn gone and two lines in its place. Spec: [f07-context-and-memory R35](../spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- `/compact`, its summary request, its journal records and its echo with `Compacted (ctrl+o to see full summary)` (existing).
- The banner that a rewind summary draws (existing, F06).
Produces:
- The banner and the saved-file line as one transcript entry, drawn by the decorated and the flat screen.
- The replacement of the compacted entries by that entry in the shell's transcript, with the `/rewind` points moved to match.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, in the classic renderer (`"tui": "default"`) and with `--ax-screen-reader`, when two Turns finish, `/compact` runs plain and then in a second case with instructions, and a third prompt follows, then the whole screen and the scrollback after each step are recorded. Verify: the new fixture tests/fixtures/context/compact-classic-120x40.json exists, names the renderer of each case, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs its decorated classic cases, then the rows match after `/compact` and after the third prompt: which Turns are gone, whether the last reply stays, and where the saved-file line wraps. Verify: a new AS2 test in `apps/cli/tests/terminal_compaction.rs` compares each case.
- [ ] AC3 Given the launch `compact` of `screen-reader-details-120x40.json` and the screen-reader cases of AC1, when Ryuzi runs them, then the flat screen shows the same lines in the same order, with the path of Ryuzi's own journal. Verify: `a_summary_and_a_validation_error_are_read_only_where_recorded` in `apps/cli/tests/terminal_screen_reader.rs` compares the rows it skips today, and a new test compares the AC1 cases.
- [ ] AC4 Given the fullscreen renderer, when `/compact` runs, then the earlier Turns stay and neither line is drawn, as `compact-120x40.json` records. Verify: `compact_changes_future_requests_and_survives_a_restart` stays green with its live screen assertions unchanged and also asserts that the banner is absent.
- [ ] AC5 Given a compaction in the classic renderer, when `/rewind` opens, then it still offers the prompts before the compaction, and restoring one brings back its Turns and the original messages. Verify: `rewind_compact_restores_the_original_messages` and `rewind_summary_after_full_compaction` in `apps/cli/src/adapters/input/tui/tests/panel.rs` pass, each also run with the classic renderer.
- [ ] AC6 Given a summary that fails, is interrupted or cannot be saved, when the command ends, then every earlier Turn stays in both renderers and no banner is drawn. Verify: `an_incomplete_summary_leaves_the_original_history_intact` runs in fullscreen and in classic.
- [ ] AC7 The ledger row of R35 cites the new tests and fixture and names ticket 37 for what is left, and the R40 row of the f02 ledger no longer lists `/compact` as a difference. Verify: `make docs-index` and `make docs-check` pass, and the two rows are read.

## Test seam

AS2 of the root spec: the executable in a pseudo-terminal at 120x40 against the loopback Provider, compared with the fixture after the name substitutions of ADR 0026. The summary's prose is Ryuzi's own (ADR 0025).

- Changed: `apps/cli/tests/terminal_compaction.rs`, `apps/cli/tests/terminal_screen_reader.rs`, and the unit tests under `apps/cli/src/adapters/input/tui/`.
- Must stay green: `terminal_sessions`, `terminal_shell`, `terminal_default_renderer`, `terminal_renderer`, and the `rewind_summarize_*` tests of `terminal_compaction`.

## Edge cases to pin

- The recording wins over this ticket. The one classic recording today has a single Turn, so it cannot show whether the last reply stays under the banner, although the journal keeps that reply for the next request.
- A second `/compact` in one Session leaves one banner on the screen, not two, unless AC1 records otherwise; add that step to the recording.
- `/export` reads the same entries. Add `/export` after `/compact` to the recording, so that the exported text follows the reference and does not lose Turns by accident.
- The journal is never shortened. Only the drawn entries change.
- A Session without a journal has no saved file, so it draws the banner alone.

## Scope

Owns: compaction/classic-screen.
Touches shared: the shell's transcript entries, the `/rewind` points, the classic reopen of the run loop.
Out of scope: automatic compaction (36), a reopened Session (37), Ctrl+O after a compaction in a decorated renderer (38), the messages of a refused or failed `/compact` (23), and the screens of the rewind summaries, which F06 owns.

## Hints (may be stale)

- The function that changes most is `Conversation::poll_operation` in `apps/cli/src/adapters/input/tui/conversation.rs`: its `Compacted` branch pushes `Entry::Summary` and the echo and removes nothing.
- Classic rows are already printed, so removing entries is not enough. The run loop in `shell.rs` clears and reopens the classic screen only when `rewinding && summary_notice.is_some()`; a compaction needs the same.
- `COMPACTED_BANNER`, `is_compacted_banner` and `show_summary` are in `rewind.rs`. `show_summary` wraps the path at 57 cells, which no fixture supports; take the wrap from AC1. The flat screen draws the banner without its `∷ ` mark.
- `conversation/key_handling.rs` counts banners when `/rewind` rebuilds the transcript, so a banner that is not from a rewind summary must not be counted as one.
- In the reference (source only, chunk-7efwbsvy.js), the presentation decides: fullscreen appends the boundary, any other replaces the message list.

## Open questions

None.
