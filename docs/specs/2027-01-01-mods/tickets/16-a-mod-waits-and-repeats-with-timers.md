---
id: mods/16
type: story
title: "A mod waits and repeats with timers"
status: ready-for-agent
blocked_by: [07, 09]
covers: [R14, R16, R20]
areas: [mods/clock]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: A mod waits and repeats with timers

## Outcome

A mod reads the time, waits, and does something again and again, without using the processor in between. Demo path: run a mod that logs once a second with `$.clock.every`, and watch its lines come.

## Why

A live pane is drawn again by a timer. Spec: mods R20 (`clock`), R16 (the four timers), R14 (an idle mod).

## Interfaces

Consumes (exists at this ticket's base):
- the QuickJS adapter for mods, with one runtime and one thread for each mod (from 01)
- the globals `AbortController` and `AbortSignal` with `abort`, `timeout` and `any` (from 07)
- `next.signal`, `next.budget`, and in a `.catch` handler `next.error` and `next.called` (from 09)
Produces (exact, because 31 and 41 build on it):
- `$.clock` with `now`, `sleep`, `after` and `every`, and the globals `setTimeout`, `setInterval`, `clearTimeout` and `clearInterval`
- timers that stop when their mod ends

## Acceptance criteria

- [ ] AC1 Given `$.clock.every(200, fn)` and `setInterval(fn, 200)` for two seconds, then `fn` runs about ten times each, and not again after `cancel()` or `clearInterval`. `after` and `setTimeout` run once. Verify: a test at AS5 that accepts 8 to 11 runs.
- [ ] AC2 Given `await $.clock.sleep(300)`, then the hook goes on after 300 ms and its budget is smaller by that time. With a `signal` that aborts, the promise rejects at once. Verify: a test at AS5 that reads `next.budget.remainingMs`.
- [ ] AC3 Given `$.clock.now()`, then it is the time in milliseconds since 1970. An interval below 1 ms counts as 1 ms. Verify: a test at AS5.
- [ ] AC4 Given an idle mod with no timer, then its thread uses no processor time over 2 seconds. Verify: a test that reads the thread's processor time before and after.
- [ ] AC5 Given a timer's function that throws, then the debug log names the plugin and the error, and the timer goes on. Verify: a test at AS5.

## Test seam

AS5 of the root spec with mods that log, and the adapter's own interface for AC4.

## Edge cases to pin

- A callback that takes longer than its interval: the runs do not pile up.
- `clearTimeout(undefined)` and an id that is gone do nothing.
- A print run does not wait for a mod's timer before it ends.

## Scope

Owns: mods/clock.
Touches shared: the table of names and the coverage list (their own blocks).
Out of scope: drawing (31).

## Open questions

None.
