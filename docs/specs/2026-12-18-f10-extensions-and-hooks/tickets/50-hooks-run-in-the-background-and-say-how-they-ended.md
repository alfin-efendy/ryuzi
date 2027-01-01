---
id: f10-extensions-and-hooks/50
type: story
title: "Hooks run in the background and say how they ended"
status: ready-for-agent
blocked_by: []
covers: [R25]
areas: [hooks/background]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 50: Hooks run in the background and say how they ended

## Outcome

A command hook with `async` or `asyncRewake`, or one that prints `{"async": true}`, runs on while the Turn goes on, and the user and the Model learn how it ended. Demo path: run a turn with an `async` PostToolUse hook that exits with 2 and read the next request.

## Why

Ryuzi waits for every hook to end and reads neither `async` nor `asyncRewake`. Spec: f10-extensions-and-hooks R25.

- A hook can also choose the background itself: its first output is `{"async": true}`, with `asyncTimeout` as its limit (chunk-56csbrsp.js, `q1e`; chunk-apeq4vjx.js, `q8r`).
- The changelog says for 2.1.345: "Fixed background hooks failing silently: you now see when one fails, and Claude gets the message of an `async` hook that exits with code 2". Ryuzi builds that form and not the older one.
- The strings of 2.1.358 hold the text for the Model: `hook ran in the background and exited with code 2, so it didn't block anything. Its stderr:`.

## Interfaces

Consumes (exists at this ticket's base):
- The command hook runner with its `timeout`, its process tree and its records (existing, ADR 0046).
- The way an ended background command is told to a running Turn and to an idle Session (existing, ADR 0091).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode and in the shell, when a hook runs in the background, then these cases are recorded with their hook log, requests, records and rows: a PreToolUse and a PostToolUse hook with `async` that end with 0, with 1 and with 2 while the Turn runs; one that ends after the Turn; `asyncRewake` with exit 2 while the Turn runs and while the Session is idle; a hook that prints `{"async":true,"asyncTimeout":2000}` and sleeps past it; one that prints `{"async":true}` and later a JSON answer with `systemMessage` and `additionalContext`; and one that still runs when the program ends. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixtures tests/fixtures/extensions/hook-background-print.json and tests/fixtures/extensions/hook-background-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given a hook with `async` true, or one whose first output is `{"async": true}`, then the event does not wait for it: the call or the next request goes on while the hook sleeps, and its end changes nothing of that event. Verify: a test at AS1 holds the hook and sees the next request first.
- [ ] AC3 Given `asyncTimeout`, then the hook ends at that limit with its process tree, and without it at the recorded default. Verify: a test at AS1 with a controllable clock fails when the limit is one second off.
- [ ] AC4 Given an `async` hook that exits with 2, then its stderr reaches the Model in the recorded place under the recorded text, in print mode and in the shell, and nothing is blocked. Verify: a test at AS1 and one at AS2 compare the fixtures.
- [ ] AC5 Given `asyncRewake` and exit 2 while the Session is idle, then a Turn starts with the hook's message as recorded. Verify: a test at AS2 compares the request and the rows.
- [ ] AC6 Given a background hook that fails in another way (another exit status, its limit, a missing program), then the shell shows the recorded notice and print mode writes what the fixture has. Verify: a test for each failure compares the fixtures.
- [ ] AC7 Given a hook that still runs when the program ends, then it is ended or left as recorded, and where Ryuzi ends it the whole process tree ends (ADR 0046). Verify: a test at AS1 looks for the hook's child process after the run.
- [ ] AC8 The ledger row of R25 cites the new fixtures and tests and loses `async` and `asyncRewake` from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 and AS2 of the root spec, observed through the hook log, the requests, the records and the rows. The short text that introduces a hook's message is compared as recorded (ADR 0046). Any longer guidance to the Model is Ryuzi's own wording (ADR 0025).

## Edge cases to pin

- `onFailure` does nothing for a hook with `async` or `asyncRewake` (the key's schema text).
- Two background hooks that end together are told in one request, in the recorded order.

## Scope

Owns: hooks/background.
Touches shared: the command hook runner.
Out of scope: the other command keys (03), and the hook types that run no command (14, 56, 57).

## Open questions

None.
