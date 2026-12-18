---
id: engine-session-and-turn/45
type: story
title: "The shell counts the tokens of saved tool-server results"
status: ready-for-agent
blocked_by: [42]
covers: [R16, SC1, SC2, SC4, R21, R22]
areas: [engine/turn-driver, shell/turn]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: The shell counts the tokens of saved tool-server results

## Outcome

When a tool-server result is saved and goes into a request, the shell counts its tokens as print mode does, provided the comparator's shell does the same. The Session input that turned the counting off for the shell is gone. Demo path: launch the shell against the mock Provider with a tool server whose result is large enough to be saved, call the tool, and see the count request in the mock Provider's log after the result.

## Why

The third drift of the spec's table: print mode counts saved tool-server results and the shell drops them. Spec: engine-session-and-turn R16, SC1, SC2, SC4, R21, R22; D9, D16, D36.

## Interfaces

Consumes (exists at this ticket's base):
- Two Session inputs the driver follows: whether saved tool-server results are counted, and whether the prompt record carries the permission mode (from 41)
- Both clients open their Session through the assembly and drive every Turn through the Session handle (from 42)
Produces (exact, because 46 builds on it):
- The driver counts saved tool-server results for both clients; the counting input no longer exists.

## Acceptance criteria

- [ ] AC1 Given the comparator, when this ticket starts, then its behaviour is recorded before any code changes, by the procedure of the epic's Binding constraints: the reference build's shell, driven with `tools/conpty-capture`, with a tool server whose result is saved and `tools/mock-provider` as the Provider. The record is a fixture under `tests/fixtures/protocols/<name>.json`. Verify: the fixture is in the first commit of the pull request, before any code change.
- [ ] AC2 Given a shell Turn whose tool-server result is saved, when the next request goes out, then the shell sends the count of that result as the fixture records. Verify: a new shell test that replays the fixture.
- [ ] AC3 Given the driver after this ticket, then it has no input that turns the counting off, and both clients count. Verify: a review; print mode's tests pass unchanged.

## Test seam

An in-crate shell test, or a pseudo-console test, replaying the fixture against a recording Provider. The existing tests guard the rest (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- If the fixture shows that the comparator's shell does not count saved tool-server results, stop after AC1: keep the fixture, change no code, and report. The spec's owner then withdraws R16 with that reason.
- If no evidence can be recorded, stop before any code change and report what blocked the measurement; R16 stays open.

## Scope

Owns: engine/turn-driver, shell/turn.
Touches shared: the driver's Session inputs, which 46 changes next.
Out of scope: how a result is saved; the prompt's mode record (46).

## Hints (may be stale)

- Print mode counts through `count_mcp_result` in `crates/ryuzi-engine/src/application/chat.rs`; before step 4, the shell's conversation request dropped it.

## Open questions

None.
