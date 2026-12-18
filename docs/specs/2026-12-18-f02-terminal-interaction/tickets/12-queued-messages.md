---
id: f02-terminal-interaction/12
type: story
title: "Enter queues a draft while a Turn runs and Ctrl+X Enter sends it at once"
status: ready-for-agent
blocked_by: [03]
covers: [R55]
areas: [composer/queued-messages]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Enter queues a draft while a Turn runs and Ctrl+X Enter sends it at once

## Outcome

While a Turn runs, Enter queues the draft, Up edits the queued messages, and Ctrl+X Enter and Ctrl+X Ctrl+S queue or send at once. Demo path: Hold a Turn running, type a draft and press Enter, Up, Ctrl+X Enter and Ctrl+X Ctrl+S in turn, and compare each frame and each Provider request with its recording.

## Why

R55 is partial: Ctrl+X Enter is not built, and `tests/fixtures/terminal/queued-prompt-120x40.json` is compared by no test. That fixture records Esc, Up, Ctrl+X Ctrl+S and a failed Turn with a queued prompt. It does not record Ctrl+X Enter, so this ticket records it first. Spec: f02-terminal-interaction R55.

## Interfaces

Consumes (exists at this ticket's base):
- The action table of ticket 03 with the default keys of the Chat context, among them Ctrl+X Enter for the queue-submit action and Ctrl+X Ctrl+S for the send-now action, and the reading of a key sequence that starts with Ctrl+X (from 03).
- The queue rows Ryuzi draws today: the row `  ⎿  Queued · ctrl+x ctrl+s to send now` and the composer placeholder `Press up to edit queued messages` (existing, `apps/cli/src/adapters/input/tui/shell.rs`).
- The send-now handling of Ctrl+X Ctrl+S (`Key::SendNow`, existing, `apps/cli/src/adapters/input/tui/keys.rs`).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Ctrl+X Enter and its Ctrl+X Ctrl+S cases that `queued-prompt-120x40.json` lacks are recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures. The cases, each with a Turn held running by the mock Provider unless it says otherwise: (a) a typed draft and Ctrl+X Enter; (b) a typed draft with one prompt already queued, and Ctrl+X Enter; (c) an empty draft and Ctrl+X Enter; (d) a typed draft and Ctrl+X Ctrl+S with nothing queued; (e) a typed draft and Ctrl+X Enter while no Turn runs. Each case records the frame rows, the drawn cursor, and the messages of every request the mock Provider receives. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given the cases of `queued-prompt-120x40.json` (Esc with a queued prompt, Up, Ctrl+X Ctrl+S, a failed Turn), when Ryuzi is driven with the same keys and the same scripted Provider replies, then its frame rows, drawn cursor and Provider requests equal the fixture's `expected` members `esc`, `up`, `sendNow` and `turnFails`. Verify: a test at the AS2 seam at 120x40.
- [ ] AC3 Given each case of AC1's fixture, when Ryuzi is driven with the same keys and replies, then its frame rows, drawn cursor and Provider requests equal the fixture's. Verify: a test at the AS2 seam at 120x40.
- [ ] AC4 The ledger row of R55 in `ledger.md` has the state `delivered` with the tests of AC2 and AC3 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The Provider requests are read from the mock Provider's log. The new recording is taken at 120x40, because the measuring harness cannot take another size, so Ryuzi's tests for this ticket run at 120x40.

## Edge cases to pin

- A key after Ctrl+X that is neither Enter nor Ctrl+S cancels the pending chord, and so does a wait of 3 seconds, and nothing is queued or sent (existing test `waiting_chord_clears_on_escape_or_timeout` in `apps/cli/src/adapters/input/tui/keys.rs`; it must still pass).
- The text in a request is the user's own text plus the functional marker `[Request interrupted by user]\n` where the fixture shows it. No other prose is sent, so ADR 0025 needs nothing here.

## Scope

Owns: composer/queued-messages.
Touches shared: the key handler of the composer, which 03 builds the action table into.
Out of scope: the chord table itself (03), a user's rebinding of these keys (05), and the key hint in the queue row following a rebinding (05).

## Hints (may be stale)

The reference's handlers of the queue-submit and send-now actions are in `chunk-7efwbsvy.js` (search `chat:queueSubmit` and `chat:sendNow`): send-now with a non-empty draft submits the draft as queued and then sends the queue at once, and with an empty draft it sends the queue at once. Ryuzi's tests for queued prompts are in `apps/cli/tests/terminal_waiting.rs` and `apps/cli/src/adapters/input/tui/tests.rs`.

## Open questions

None.
