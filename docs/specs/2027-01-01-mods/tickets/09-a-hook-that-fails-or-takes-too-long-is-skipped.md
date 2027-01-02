---
id: mods/09
type: story
title: "A hook that fails or takes too long is skipped"
status: ready-for-agent
blocked_by: [07, 08]
covers: [R13]
areas: [mods/bounds]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: A hook that fails or takes too long is skipped

## Outcome

A prompt goes its way although a mod's hook threw, answered nonsense or did not end, and the debug log says which hook it was. Demo path: run a mod whose `prompt.submit` hook throws, send a prompt, and see it answered.

## Why

A mod that fails must cost the Session that mod and nothing else. Spec: mods R13, and the limits of time under "Constraints".

## Interfaces

Consumes (exists at this ticket's base):
- the chain of hooks, in which `next(e)` runs what is beneath (from 08)
- the globals `AbortController` and `AbortSignal` with `abort`, `timeout` and `any` (from 07)
Produces (exact, because 10 to 15 and 24 build on it):
- the skipping of a hook that throws, answers with a wrong shape or uses up its time. Its `.catch` handler answers in its place when there is one
- `next.signal`, `next.budget`, and in a `.catch` handler `next.error` and `next.called`
- the check of each event's answer and of an `e` that is passed on, with the fields that a hook cannot change

## Acceptance criteria

- [ ] AC1 Given a hook that throws before it calls `next`, then the chain runs without it. Given one that throws after `next` answered, then that answer stands and nothing runs twice. Verify: a test at AS5 for both, with a command that counts its runs.
- [ ] AC2 Given a hook that answers `{ text: 5 }`, or that passes on an `e` with another `turnId`, then it is skipped as in AC1. Verify: a test at AS5 for both.
- [ ] AC3 Given a `.catch` handler, then it answers in place of a hook that threw, misreturned or overran. It reads `next.error.kind`, `next.error.message`, `next.error.budget` and `next.called`, and a second `next(e)` in it gives the first answer and runs nothing. When it returns `undefined` or fails, the hook is skipped. Verify: a test at AS5 for each.
- [ ] AC4 Given a hook that uses its 40 seconds of own time, then it is skipped and `next.signal` is aborted. A `.catch` handler has 15 seconds, and a hook may use 5 seconds after the abort. Waiting for `next` or for a call on `$` does not count, and waiting for a timer does. Verify: a test with shorter bounds in the default lane, and the values read from one place.
- [ ] AC5 Given a hook that answers while `next` still runs, then what runs beneath is aborted. Given Escape while a Turn waits for a hook, then `next.signal` of that hook is aborted and its later answer has no effect. Verify: a test at AS5 and one at AS2.
- [ ] AC6 Given a skipped hook, then the debug log has one line with the plugin, the event and the reason, and neither the transcript nor stdout shows it. Verify: a test at AS5.

## Test seam

AS5 of the root spec with mods that fail in each way, and AS2 for Escape. The bounds are shorter in the tests, and the values of the table under "Constraints" are checked in one test.

## Edge cases to pin

- `throw undefined` and `throw 'text'` have a reason too.
- A promise that is never settled, in a hook and in a `.catch` handler.
- `next` called after the hook ended has no effect.
- Ctrl+C in a print run while a hook runs ends the program.

## Scope

Owns: mods/bounds.
Touches shared: the table of names and the coverage list.
Out of scope: a mod that does not give way (14), and the limits of single calls on `$`, which come with their members.

## Open questions

None.
