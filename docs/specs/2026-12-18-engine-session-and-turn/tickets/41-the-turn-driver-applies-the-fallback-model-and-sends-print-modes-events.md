---
id: engine-session-and-turn/41
type: task
title: "The Turn driver applies the fallback Model and sends print mode's events"
status: ready-for-agent
blocked_by: [40]
covers: [R12, SC1, SC4, R21]
areas: [engine/turn-driver]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: The Turn driver applies the fallback Model and sends print mode's events

## Outcome

The driver applies the one-time fallback Model that print mode applies today, and sends the events print mode needs beyond the shell's: the fallback notice, the Stop-hook block, and the hook events print mode writes in `stream-json`, the PostToolUse and PostToolUseFailure progress among them. It follows two launch inputs that 34 stored on the Session and that differ between the clients today: whether saved tool-server results are counted, and whether the prompt record carries the permission mode. The shell's Turns, which 38 ran with counting off and the mode recorded, now take both from the values the shell sets at 35. The shell ignores the new events. Print mode still runs its own loop until 42.

## Why

The second expand step of R12, so that 42 can move print mode without changing its output. Spec: engine-session-and-turn R12, SC1, SC4, R21; Design, "Events"; D9, D12, D20, D37.

## Interfaces

Consumes (exists at this ticket's base):
- Turn options given at submit: a budget in US dollars and a turn limit (from 40)
- The engine's event type (from 38)
- Two launch inputs stored on the Session for the Turn driver: whether saved tool-server results are counted, and whether the prompt record carries the permission mode. (from 34)
- The shell sets the two launch inputs of 34 for the Turn driver: the counting of saved tool-server results off, the prompt's mode record on. (from 35)
Produces (exact, because 42, 45 and 46 build on it):
- Turn options gain a fallback Model, which the driver uses once, as print mode's `dispatch` does today.
- Events gain: the fallback notice; the Stop-hook block; the hook events print mode writes in `stream-json`, the PostToolUse and PostToolUseFailure progress among them.
- Two Session inputs the driver follows: whether saved tool-server results are counted, and whether the prompt record carries the permission mode. They are the launch inputs of 34, read from the Session. Print mode sets the first and not the second; the shell sets the second and not the first (D9).

## Acceptance criteria

- [ ] AC1 Given a request that fails the way that triggers print mode's fallback today, when the driver runs the Turn with a fallback Model, then it sends the request once more to the fallback Model and sends the fallback notice event. Verify: a new unit test at the handle, with the values of print mode's existing fallback test.
- [ ] AC2 Given a PostToolUse hook that reports progress, when its tool call ends, then the driver sends the progress as a hook event, with the fields print mode writes today. Verify: a new unit test at the handle.
- [ ] AC3 Given a Stop hook that blocks, when the reply holds no tool call, then the driver sends the Stop-hook block event, adds the reminder, and asks again, capped as print mode caps it today. Verify: a new unit test at the handle.
- [ ] AC4 Given the counting input on, when a saved tool-server result goes into a request, then the driver counts it as print mode does through `count_mcp_result`. Given the input off, it does not. Verify: a new unit test at the handle.
- [ ] AC5 Given the prompt-mode input on, when the driver records the prompt, then the record carries the Session's permission mode; given it off, the record carries none. Verify: a new unit test at the handle.
- [ ] AC6 Given a shell Session opened with the shell's launch inputs, when a Turn saves a tool-server result and records its prompt, then the driver counts nothing and the prompt record carries the mode, read from the Session's inputs and not fixed in the Turn. Verify: a new unit test at the handle with the shell's launch inputs; the shell's in-crate tests pass unchanged.

## Test seam

The handle as a unit with a recording Provider. The existing tests guard both clients, names and assertions unchanged (SC1).

## Scope

Owns: engine/turn-driver.
Touches shared: none. The shell's values of the two inputs were set at 35; this ticket makes the driver read them for the shell's Turns.
Out of scope: moving print mode onto the driver, where print mode's values take effect (42); removing the two inputs (45, 46); drawing hook progress in the shell (R19, withdrawn).

## Hints (may be stale)

- Print mode's fallback is in `dispatch` in `apps/cli/src/adapters/input/print.rs`; its Stop-hook loop and its PostToolUse progress are in `Configured::send` in the same file.
- `count_mcp_result` is in `crates/ryuzi-engine/src/application/chat.rs`.

## Open questions

None.
