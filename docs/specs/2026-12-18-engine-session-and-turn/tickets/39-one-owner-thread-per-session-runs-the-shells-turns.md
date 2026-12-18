---
id: engine-session-and-turn/39
type: task
title: "One owner thread per Session runs the shell's Turns"
status: ready-for-agent
blocked_by: [38]
covers: [R11, R13, SC1, SC4, R21]
areas: [engine/turn-driver, shell/conversation]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: One owner thread per Session runs the shell's Turns

## Outcome

Opening a Session starts its owner thread and gives the client a handle. Through the handle the client submits a prompt, reads the events from one channel, answers each question on the reply channel it carries, and interrupts the running Turn. The shell submits its prompts and its background-end notification Turns through the handle, and its `stop_turn` calls the handle's interrupt. The shell no longer starts a thread per Turn, and behaves as before.

## Why

The migrate step of R11 and the shell's side of R13. Spec: engine-session-and-turn R11, R13, SC1, SC4, R21; Design, "Turn driver" and "Interrupt"; D3, D11, D37, D38.

## Interfaces

Consumes (exists at this ticket's base):
- An engine Turn in `crates/ryuzi-engine/src/application/` and the engine's event type (from 38)
Produces (exact, because 40, 41 and 42 build on it):
- The Session handle: submit a prompt with the Turn's pinned `Outgoing`; read the events from one channel. Through the same handle the client answers each question on the reply channel it carries, and interrupts the running Turn. Dropping the handle ends the owner thread after the running Turn stops.
- The interrupt does what `stop_turn` does today: it closes the tool results, takes the Turn's saved messages and worker log, signals the request and cancels tool work. It returns one of three answers:
  - still stopping, while the prompt's record is not confirmed
  - the recording failure
  - the saved messages, which the client records as the interruption
- A notification Turn submitted through the handle runs with tool hooks and without UserPromptSubmit or Stop hooks.

## Acceptance criteria

- [ ] AC1 Given a shell Session, when two prompts are submitted one after the other, then both Turns run on the Session's one owner thread. Verify: a new unit test at the handle that compares the thread of both Turns.
- [ ] AC2 Given a Turn that waits for a permission answer, when the client interrupts, then the wait ends, the tool work is cancelled, and the interrupt returns the saved messages. Verify: a new unit test at the handle.
- [ ] AC3 Given an interrupt before the prompt's record is confirmed, then the interrupt answers that the Turn is still stopping, and a later call after the record returns the saved messages. Verify: a new unit test at the handle.
- [ ] AC4 Given a client that drops its handle during a Turn, then the owner thread ends after that Turn stops, and no further Turn runs. Verify: a new unit test at the handle.
- [ ] AC5 Given the shell's submit and interruption code, when it is searched, then it starts no thread for a Turn. Verify: the search and a review of the diff.

## Test seam

The handle as a unit. The shell's in-crate tests guard the behaviour, names and assertions unchanged (SC1). `apps/cli/tests/terminal_turn_keys.rs` runs in the gate at the landing; running it once before review is advised, because it drives the shell's stop keys.

## Edge cases to pin

- A second prompt submitted during a Turn is queued and taken by the Turn, as the shell does today.
- The shell's `notify` still decides when a background end becomes a notification Turn; it submits that Turn through the handle.

## Scope

Owns: engine/turn-driver, shell/conversation.
Touches shared: the shell's submit, interruption and poll modules from the split of `conversation.rs` (09).
Out of scope: print mode's Turns (40 to 42); several Sessions in one process (no test, as the spec says).

## Hints (may be stale)

- `stop_turn`, `poll_stop` and `notify` are methods of `Conversation`, now in the modules of 09.

## Open questions

None.
