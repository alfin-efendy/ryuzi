---
id: engine-session-and-turn/53
type: task
title: "The Turn driver gains what print mode's Turns need"
status: ready-for-agent
blocked_by: [41]
covers: [R11, R12, SC1, SC4, R21]
areas: [engine/turn-driver]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 53: The Turn driver gains what print mode's Turns need

## Outcome

The Turn driver provides the interfaces that print mode needs to replace its own Turn loop and keep its output, cost and error behaviour. Each interface has a unit test at the Session handle. Print mode still runs its own loop until 42.

## Why

The last expand step of R12, split from 42 under D56. It also provides the prompt-hook placement of D54 and preserves each client's failed sub-agent request outcome through the input of D55. Spec: engine-session-and-turn R11, R12, SC1, SC4, R21, D54 to D56. See Design, "Turn driver" and "Events".

## Interfaces

Consumes (exists at this ticket's base):
- The Session handle and its interrupt token (from 39)
- The Session's running cost total, pricing and the Turn options for budget and turn limit (from 40)
- Turn options gain a fallback Model, and the driver sends the fallback notice, Stop-hook block and hook events. The Session inputs govern result counting and the prompt's mode record (from 41)
- A Session call that runs the Session's SessionStart hooks for startup, resume or clear on the client's thread (from 38)
Produces (exact, because 42 and 54 build on it):
- Driver events for the background task ends the Turn takes up and the background task starts, with the information print mode records today.
- A debug request hook in the Environment, called before each request with the dispatch destination.
- The final Model with the Turn's end event, including the Model that answered after a Combo or a fallback.
- A Session call that charges a client's own request to the Session's running total, using the answering Model and its usage.
- The journal shared between the client and driver as an `Arc<Mutex<Recorder>>`, when a journal exists.
- A Session call that runs UserPromptSubmit on the client's thread, returning the outcome and hook progress and keeping the prompt's hook context. A Turn flag tells the driver to skip UserPromptSubmit when it already ran (D54).
- A Session input that chooses whether a failed sub-agent request other than an interrupt ends as the sub-agent's failure or as the Turn's error (D55).

## Acceptance criteria

- [ ] AC1 Given a Turn that takes up a background task's end or starts a background task, when the driver runs it with print mode's entrypoint, then the client receives events with the information that print mode records for `ended`, `ended_now` and `began` today. Verify: a new unit test at the handle for the ends and starts.
- [ ] AC2 Given an Environment with a debug request hook, when the driver dispatches each request, then it calls the hook before the request with the destination print mode uses in the `[API REQUEST] dispatching to` line. Verify: a new unit test at the handle that checks the destinations and the order of hook calls and dispatches.
- [ ] AC3 Given a Turn whose request uses a Combo or falls back to another Model, when the Turn ends, then the end event carries the final Model that answered. Verify: a new unit test at the handle with both cases.
- [ ] AC4 Given a Session in which the client makes its own automatic compaction request, when the client charges its usage through the Session call, then the running cost total includes that charge at the answering Model's price. The next Turn's budget sees the charge and its spent usage still describes the Turn. Verify: a new unit test at the handle.
- [ ] AC5 Given a Session with a journal whose Recorder the client and the driver share, when the client records outside a Turn and the driver records within it, then the same journal contains both records in order. Verify: a new unit test at the handle, including a Session with no journal.
- [ ] AC6 Given a prompt whose UserPromptSubmit hooks the client runs through the Session call before submitting the Turn, when the call succeeds, then the hook progress and context reach the client and the next request as today. The Turn submitted with the hooks-already-ran flag records the prompt and runs the hooks zero more times. A block comes back to the caller before submit. With the flag unset, the driver runs the hooks inside the Turn, as in the shell. Verify: a new unit test at the handle for these cases.
- [ ] AC7 Given a failed sub-agent request other than an interrupt, when the driver runs a Turn, then with the print-mode Session input the Agent call fails as `TurnError::Failed(reason)` and the Turn goes on. With the shell's input the Turn ends with the Provider error. An interrupt still interrupts in either case. Verify: a new unit test at the handle for both inputs and the interrupt case.

## Test seam

The Session handle as a unit, with a recording Provider, hooks and Recorder. Each criterion has its own test at the handle. The existing shell and print tests guard behaviour with their names and assertions unchanged (SC1).

## Edge cases to pin

- The Session can charge compaction before the prompt is submitted, so the cost is present even before the Turn starts.
- A notification Turn keeps running with tool hooks and without UserPromptSubmit or Stop hooks.
- The shell keeps its prompt-hook placement and failed sub-agent request outcome. The shell ignores the new background events and needs no print debug hook.
- A Session without a journal still drives its Turns.

## Scope

Owns: engine/turn-driver.
Touches shared: the Session inputs, the Environment and the journal recorder.
Out of scope: moving print mode onto the handle or mapping the new interfaces to its records (42); changing the failed sub-agent request outcome in either client (54).

## Hints (may be stale)

- The current print loop and its pre-prompt steps are in `apps/cli/src/adapters/input/print.rs`. Its `Configured::send` uses `Actions::take_up_ends`, `ended_now` and `began`. Its `user_prompt` runs UserPromptSubmit before automatic compaction and the dispatch check.
- The print test `print_debug_turn_and_request_lines_follow_what_happened` in `apps/cli/tests/print/debug.rs` guards the debug output.
- Print mode's opened journal holds the recorder. The driver's Turn uses the shared recorder.

## Open questions

None.
