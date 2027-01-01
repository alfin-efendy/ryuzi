---
id: f07-context-and-memory/44
type: story
title: "The classic renderer keeps the compacted messages in its scrollback"
status: ready-for-agent
blocked_by: []
covers: [R35, R37]
areas: [compaction/classic-scrollback]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: The classic renderer keeps the compacted messages in its scrollback

## Outcome

After `/compact` or an automatic compaction in the classic renderer, the earlier messages are still in the terminal's scrollback. Screen-reader mode replaces them, as today. Demo path: finish two Turns with `"tui": "default"`, run `/compact`, scroll up and read both Turns.

## Why

2.1.352 reversed what Ryuzi built from 2.1.337: "Fixed `/compact` and auto-compaction erasing the messages on screen in the classic renderer; they now stay in scrollback, except in screen reader mode". Tickets 35, 36 and 37 erase the screen and draw the conversation from its banner on. Spec: f07-context-and-memory R35, R37.

Two smaller differences of the same screen stand in the ledger row of R35 and have no ticket: after a classic compaction the reference's `/rewind` list also offers `/export`, and its flat list is numbered and takes Enter, where Ryuzi's holds only `/compact` and `/clear`, has no numbers, and a digit answers at once.

## Interfaces

Consumes (exists at this ticket's base):
- The banner and the saved-file line, the replacement of the compacted entries, and the rewind points that move with them (existing, from tickets 35 to 38).
- The recordings of 2.1.337, `tests/fixtures/context/compact-classic-120x40.json`, `tests/fixtures/context/auto-compact-screen-120x40.json` and `tests/fixtures/context/compact-resume-120x40.json` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run at 120x40 in the classic renderer, then the whole screen and the scrollback after each step are recorded as tests/fixtures/context/compact-classic-scrollback-120x40.json. The cases are (a) two Turns, `/compact`, a third prompt and a second `/compact`; (b) an automatic compaction before a prompt and one between the rounds of a Turn; (c) Ctrl+O twice after `/compact`; (d) `/rewind` after `/compact`, with the keys that choose an entry; (e) `/export` and then `/rewind`; (f) `--continue` of the Session of (a); (g) case (a) with `--ax-screen-reader`. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the cases (a) and (b), when Ryuzi runs them, then no row that stood in the scrollback is erased or printed a second time, and the rows after the compaction equal the recording. Verify: a test at the shell seam compares the screen and the scrollback of each step.
- [ ] AC3 Given case (c), then the detailed transcript and the way back equal the recording, and no row is printed twice. Verify: the same test.
- [ ] AC4 Given the cases (d) and (e), then the list's entries, their numbers and the keys that choose one equal the recording, and restoring a prompt gives its Turns and its messages. Verify: a test at the shell seam compares the list and the next request.
- [ ] AC5 Given case (f), then the reopened Session starts where the recording starts it. Verify: the same test.
- [ ] AC6 Given case (g), then the flat screen still replaces the earlier Turns. Verify: `compaction_is_read_as_the_classic_recording_reads_it` and `a_summary_and_a_validation_error_are_read_only_where_recorded` in `apps/cli/tests/terminal_screen_reader.rs` stay green, or follow the new recording where it differs.
- [ ] AC7 Given the new tests, when the ledger is updated, then the rows of R35 and R37 in `ledger.md` cite the new fixture for the decorated classic renderer, and their gaps no longer name these differences. Verify: `make docs-index` and `make docs-check` pass, and both rows are read.

## Test seam

AS2 of the root spec at 120x40 against the loopback Provider, whose scripted replies report the `usage` that fills the window.

- Changed: the decorated classic cases of `the_classic_renderer_replaces_the_compacted_turns`, `an_automatic_compaction_leaves_the_recorded_screen` and `a_reopened_session_starts_at_its_last_compaction_in_the_classic_renderer` in `apps/cli/tests/terminal_compaction.rs`, and the `classic_compaction_*` unit tests in `apps/cli/src/adapters/input/tui/tests/panel.rs`.
- Must stay green: every fullscreen case of the same tests, and `terminal_sessions`, `terminal_shell` and `terminal_default_renderer`.

## Edge cases to pin

- The recording wins over this ticket: the changelog says where the messages stay, not whether the banner is still drawn.
- A failed or interrupted compaction changes no row, as today.
- A resize after a compaction draws the classic screen again. What stands in the scrollback by then is not touched.

## Scope

Owns: compaction/classic-scrollback.
Touches shared: the shell's transcript entries, the rewind points (f06/R22) and the classic reopen of the run loop.
Out of scope: what the next request holds (45), fullscreen, and the wording of the summary.

## Hints (may be stale)

The run loop in `apps/cli/src/adapters/input/tui/shell.rs` clears and reopens the classic screen when `compacted` is set. That step is what the change removes for the decorated renderer.

## Open questions

None.
