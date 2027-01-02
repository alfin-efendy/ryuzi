---
id: mods/13
type: story
title: "A mod hears the end of a Session"
status: ready-for-agent
blocked_by: [09]
covers: [R10, R17]
areas: [mods/session-end]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: A mod hears the end of a Session

## Outcome

A mod can save its work when the program ends, at `/clear` and at a resume inside the shell. Demo path: run a mod that writes a file at `session.end`, run `/clear`, leave the shell, and read the two reasons in the file.

## Why

Nothing in Ryuzi tells anybody today that a Session ends. Spec: mods R10, R17 (`session.end`).

## Interfaces

Consumes (exists at this ticket's base):
- the port for mods, with its four operations (from 01)
- the skipping of a hook that fails, and its `.catch` handler (from 09)
Produces (exact, because 41 builds on it):
- the event `session.end` with its `reason`, `sessionId` and `resume.id`, raised for all mods or for one

## Acceptance criteria

- [ ] AC1 Given the end of a print run, then each mod hears `session.end` once with the reason `other`. Given the end of the shell by its own exit, then the reason is `prompt_input_exit`. Verify: a test at AS5 and one at AS2.
- [ ] AC2 Given `/clear`, then the reason is `clear` and `sessionId` is that of the Session that ended. Given a resume inside the shell, then it is `resume`. In both cases `session.start` does not follow. Verify: a test at AS2 for both.
- [ ] AC3 Given three mods whose hooks each wait one second, then all run side by side and the program ends. Given one that never ends, then the program ends 1.5 seconds after the event was raised. Verify: a test at AS5 that measures the end against a bound of 3 seconds.
- [ ] AC4 Given Ctrl+C in a print run, then the mods hear the event within the same 1.5 seconds. Verify: a test at AS5.

## Test seam

AS5 of the root spec for print runs, and AS2 for the shell.

## Edge cases to pin

- A mod that is still loading when the program ends hears nothing.
- The store and the files that a mod wrote in the hook are complete when the program has ended.

## Scope

Owns: mods/session-end.
Touches shared: the end of the program, `/clear` and the resume of the shell.
Out of scope: the reason `unload` (41).

## Hints (may be stale)

- f10-extensions-and-hooks/08 builds the SessionEnd commands at the same ends. Whichever lands second uses the other's place.

## Open questions

None.
