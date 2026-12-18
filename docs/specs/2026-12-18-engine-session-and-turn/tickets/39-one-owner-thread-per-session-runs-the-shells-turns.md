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

The migrate step of R11 and the shell's side of R13. Spec: engine-session-and-turn R11, R13, SC1, SC4, R21; Design, "Turn driver" and "Interrupt"; D3, D11, D37, D38, D53.

## Interfaces

Consumes (exists at this ticket's base):
- An engine Turn in `crates/ryuzi-engine/src/application/` and the engine's event type (from 38)
- The Turn's worker log as an engine type, and a Turn with no Actions (from 38)
Produces (exact, because 40, 41 and 42 build on it):
- The Session handle: submit a prompt with the Turn's pinned `Outgoing`; read the events from one channel. Through the same handle the client answers each question on the reply channel it carries, and interrupts the running Turn. Dropping the handle ends the owner thread after the running Turn stops. A handle can also be made without a Session assembly, for a `Conversation` with no Actions, whose Turns run with no Actions; its owner thread starts when the handle is made.
- The interrupt does what `stop_turn` does today: it closes the tool results, takes the Turn's saved messages and worker log, signals the request and cancels tool work. It returns one of three answers:
  - still stopping, while the prompt's record is not confirmed
  - the recording failure
  - the saved messages, which the client records as the interruption
- The handle lets the client's thread read the Turn's worker log outside the interrupt, as the shell's poll and its finishing of an interruption do today.
- The handle tells whether an interrupted Turn has ended. It replaces `JoinHandle::is_finished` of the Turn's thread in `Conversation::can_resume`, which has no such thread once one owner thread serves every Turn.
- An interrupt token taken from the handle: a value that is `Clone` and `Send`, with the same effect as the handle's interrupt, usable from another thread while the client's thread waits on the event channel. 42 hands it to print mode's console hook. A caller that only wants the Turn stopped may ignore its three answers.
- A notification Turn submitted through the handle runs with tool hooks and without UserPromptSubmit or Stop hooks.

## Acceptance criteria

- [ ] AC1 Given a shell Session, when two prompts are submitted one after the other, then both Turns start on the Session's one owner thread. Verify: a new unit test at the handle that compares the thread of both Turns.
- [ ] AC2 Given a Turn that waits for a permission answer, when the client interrupts, then the wait ends, the tool work is cancelled, and the interrupt returns the saved messages. Verify: a new unit test at the handle.
- [ ] AC3 Given an interrupt before the prompt's record is confirmed, then the interrupt answers that the Turn is still stopping, and a later call after the record returns the saved messages. Verify: a new unit test at the handle.
- [ ] AC4 Given a client that drops its handle during a Turn, then the owner thread ends after that Turn stops, and no further Turn runs. Verify: a new unit test at the handle.
- [ ] AC5 Given the shell's submit and interruption code, when it is searched, then it starts no thread for a Turn, also for a `Conversation` built with no Actions. Verify: the search and a review of the diff; the in-crate tests that build a `Conversation` with `talk(chat)` pass unchanged.
- [ ] AC6 Given an interrupted Turn that is still running, when the client asks whether it has ended, then the handle says no, and after the Turn stops it says yes. `can_resume` reads that answer instead of the finished state of a thread. Verify: a new unit test at the handle.
- [ ] AC7 Given a handle with no Actions, when a prompt is submitted, then the request carries no tools, the reply is recorded and the end event arrives. Verify: a new unit test at the handle.
- [ ] AC8 Given a Turn running while the client's thread waits on the event channel, when another thread calls the interrupt token, then the request is signalled, tool work is cancelled and the Turn ends. Verify: a new unit test at the handle that moves the token to another thread.
- [ ] AC9 Given a Turn that the client interrupted and that is still ending, when the next prompt is submitted, then the next Turn starts at once without waiting for it, and the interrupted Turn's late writes are fenced as today (D53). Verify: a new unit test at the handle; the shell's tests `waiting_replacement_keeps_results_and_fences_late_writes` and `esc_during_a_retry_wait_withdraws_the_turn_and_gives_back_the_prompt` pass unchanged.

## Test seam

The handle as a unit. The shell's in-crate tests guard the behaviour, names and assertions unchanged (SC1). `apps/cli/tests/terminal_turn_keys.rs` runs in the gate at the landing; running it once before review is advised, because it drives the shell's stop keys.

## Edge cases to pin

- A second prompt submitted during a Turn is queued and taken by the Turn, as the shell does today.
- An interrupted Turn finishes on a thread of its own; the next Turn does not wait for it (D53).
- The shell's `notify` still decides when a background end becomes a notification Turn; it submits that Turn through the handle.

## Scope

Owns: engine/turn-driver, shell/conversation.
Touches shared: the shell's submit, interruption and poll modules from the split of `conversation.rs` (09).
Out of scope: print mode's Turns (40 to 42); several Sessions in one process (no test, as the spec says).

## Hints (may be stale)

- `stop_turn`, `poll_stop` and `notify` are methods of `Conversation`, now in the modules of 09.

## Open questions

None.
