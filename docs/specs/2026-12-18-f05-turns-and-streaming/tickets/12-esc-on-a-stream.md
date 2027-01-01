---
id: f05-turns-and-streaming/12
type: story
title: "Esc during a stream and before the first delta match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R17, R18]
areas: [turn/esc-stream]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Esc during a stream and before the first delta match their fixtures

## Outcome

Esc during an interactive stream commits the partial reply with the interruption row. Esc before the first delta, or during a retry wait, withdraws the Turn when the composer is empty, and interrupts it when the composer holds a draft. All of it matches the six recorded fixtures. Demo path: run the new terminal tests and see each recorded frame pass.

## Why

Six fixtures are compared by no test. In the classic renderer a prompt that is taken back stays printed above the composer, where the recording takes it off the screen. And the reference often ignored the next message after Esc on `/compact` or on a `!` command, or after `/rewind` to a command, until 2.1.346 (changelog 2.1.346), so the request that follows those is pinned here. Spec: f05-turns-and-streaming R17, R18.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/terminal/esc-interrupt-then-second-prompt-120x40.json`, when Esc ends a stream after `Alpha` and a second prompt follows, then `● Alpha` and `∷ Interrupted · What should Ryuzi do instead?` are committed, the composer keeps focus with an empty draft, a delta sent after the Esc writes nothing, and the second main request holds the assistant text `Alpha\n` and then one user message made of `[Request interrupted by user]\n` and `Second prompt.`. Verify: a test at the interactive seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/esc-with-draft-120x40.json`, when Esc is pressed while a Turn streams and the composer holds a draft, then `● Alpha` and the interruption row are committed, the draft stays in the composer and is not sent, and the next Enter sends a request that holds `Alpha\n`, `[Request interrupted by user]\n` and the draft. Given `tests/fixtures/terminal/escape-menu-open-120x40.json`, when Esc is pressed with the slash menu open, then the first Esc closes the menu and keeps the draft `/mod`, a second Esc interrupts a Turn that still runs (the next request holds `MENU_ACTIVE`, the interruption marker and `MENU_NEXT`, and no `MENU_LATE`), and a second Esc after the reply has arrived shows `esc again to clear`. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC3 Given `tests/fixtures/terminal/escape-before-delta-120x40.json` (the stream stops after `message_start`, or after `content_block_start`) and `tests/fixtures/terminal/esc-early-reset-waits-120x40.json` (the connection is reset before the status line once, twice and three times), when Esc is pressed with an empty composer before the first delta or in the wait after a reset, then the Turn is withdrawn: the prompt row leaves the transcript, no spinner row, retry row or interruption row is drawn, the prompt is back in the composer, and no request is sent after the Esc. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC4 Given `tests/fixtures/terminal/escape-before-delta-120x40.json`, when `NODELTA_NEXT` is typed after the Esc and sent, then the next request holds one user text block `NODELTA_INPUTNODELTA_NEXT`, with no assistant block and no interruption marker. Verify: the same test compares the two requests the mock Provider received.
- [ ] AC5 The ledger row of R18 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and the row of R17 has the same, or as its only gap what becomes of a queued prompt after Esc, which 14 settles. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC6 Given `tests/fixtures/terminal/draft-escape-120x40.json`, when Esc is pressed with a draft in the composer while the request is held before its first event, or while a retry waits, then the Turn is interrupted and not withdrawn: the interruption row is drawn, the prompt stays in the transcript, the draft stays, no further request is sent, and after the draft is cleared and `DRAFT_NEXT` is sent, the request holds `DRAFT_ACTIVE\n`, `[Request interrupted by user]\n` and `DRAFT_NEXT`. When the Turn has already ended, Esc over a draft shows `esc again to clear` and sends nothing. Verify: a test at the interactive seam compares the three runs of the fixture.
- [ ] AC7 Given the case `classic-color` of `tests/fixtures/background/classic-launches-120x40.json`, when Esc withdraws the Turn in the classic renderer, then the prompt's rows leave the screen and the prompt stands in the composer only. Verify: a test at the interactive seam compares the fixture's rows.
- [ ] AC8 The requests of 2.1.358 after Esc on a running `/compact`, after Esc on a running `!` command, and after `/rewind` to a command, each followed by `NEXT_AFTER_ESC`, are recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as the new fixture tests/fixtures/terminal/esc-on-a-command-120x40.json. Given the same steps in Ryuzi, then the last user message of the next request ends with `NEXT_AFTER_ESC`, no interruption marker follows it, and what the command left in the history equals the recording, without the command records that ADR 0013 keeps out of a request. Verify: a test at the interactive seam compares the requests. The `!` case may have to be recorded outside the sandbox.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

Rows are compared as the fixture's `normalizations` say. Three differences are not compared here: the footer's mode label (the reference starts in auto mode and Ryuzi in `default`, ADR 0025), the spinner verb, tip row and timings (F02), and the product name, which reads `Ryuzi` where the fixture reads `Claude` (ADR 0003).

Requests are compared by model, stream flag, message roles and order, and the functional text: the prompts, the partial reply and `[Request interrupted by user]`. The system prompt, the reminder and the environment text are Ryuzi's own wording (ADR 0025), so a test checks where they stand and not their characters. Title requests are F06's and are not compared.

## Edge cases to pin

- Esc over a draft before the first event interrupts the Turn. The withdrawal of AC3 holds for an empty composer.

## Scope

Owns: turn/esc-stream.
Touches shared: none.
Out of scope: Esc during a running tool (13), what Esc does to a queued prompt (14), the Esc key binding (F02), and the countdown rows of a retry wait (17).

## Hints (may be stale)

The existing tests are in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/tests/terminal_retry.rs`. The test `esc_before_the_first_event_withdraws_the_turn_on_the_pseudo_console` already compares that the prompt sent again after a withdrawal is byte-identical to the first.

## Open questions

None.
