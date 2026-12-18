---
id: f12-background-and-delegated-work/34
type: story
title: "ScheduleWakeup paces the dynamic /loop"
status: ready-for-agent
blocked_by: [33]
covers: [R74]
areas: [scheduling-loop]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: ScheduleWakeup paces the dynamic /loop

## Outcome

A Model can pace a dynamic `/loop` with ScheduleWakeup: it schedules the next tick, records a tick in which nothing changed, or stops the loop. Demo path: in the shell, type `/loop` with a task and no interval. The Model works on it and calls ScheduleWakeup with a delay, the same prompt comes back after the delay, and a call with `stop` true ends the loop.

## Why

The open work of R74. Spec: f12-background-and-delegated-work R74.

## Interfaces

Consumes (exists at this ticket's base):
- `CronCreate` (from 33). A loop with an interval uses it to make its recurring job.
- `the job scheduler` (from 33). A wake-up uses it to enqueue its prompt as the next Turn.
- The print request's tool list in its recorded order (existing, `apps/cli/tests/common/mod.rs`, `OFFERED`).
Produces (exact, because 35 builds on it):
- `ScheduleWakeup`: an eager tool, offered in every print request, that takes the number `delaySeconds`, the strings `reason` and `prompt` and the booleans `stop` and `noop`, none of them required by the schema.

## Acceptance criteria

- [ ] AC1 Given a print request, then `ScheduleWakeup` is offered after `Read` and before `Skill` (the recorded relative order of the tools Ryuzi offers), with `delaySeconds` (number), `reason` (string), `prompt` (string), `stop` (boolean) and `noop` (boolean), and no required member. Verify: an AS3 test with the mock Provider, against the `ScheduleWakeup` entry of `tests/fixtures/background/subagent-offer-print.json`. The tool's description is Ryuzi's own wording (ADR 0025, ADR 0079) and is compared only by the facts it carries: the delay is clamped to 60 to 3600 seconds, `prompt` is the `/loop` input to run at wake-up, `stop` ends the loop, and `noop` says nothing changed.
- [ ] AC2 Given a call with `delaySeconds` 120, a `reason` and a `prompt`, then the call is neither asked about nor denied in print mode, and its result starts with `Next wakeup scheduled for <time> (in 120s)`. The text after that first sentence is guidance and is Ryuzi's own wording. It carries two facts: the Model ends its turn, and it is called again when the wake-up fires or a task notification arrives. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`. `<time>` is the recording's normalized value.
- [ ] AC3 Given `delaySeconds` 5, then the call schedules 60 seconds and the result names the clamped value with the recorded clamp note. Given `delaySeconds` 7200, then it schedules 3600 seconds, with the clamp note. Verify: an AS3 test against the same recording as AC2.
- [ ] AC4 Given a call with `stop` true and no other member, then no wake-up is left pending and the result starts with `Loop stopped`. It states how many pending wake-ups the call cancelled, and that a fixed-interval `/loop` (a recurring job) is not stopped by it and is cancelled with CronDelete. Verify: an AS3 test against the same recording as AC2, which first schedules one wake-up and then stops, and also stops with none pending. The facts are compared, and the words after `Loop stopped` are Ryuzi's own.
- [ ] AC5 Given a call that has neither `stop` true nor both `delaySeconds` and `reason`, then the call fails with the recorded error and schedules nothing. Verify: an AS3 test against the same recording as AC2.
- [ ] AC6 Given a shell in which the Model scheduled a wake-up of 60 seconds with `prompt` `check the build`, when the 60 seconds are over and the shell is idle, then `check the build` is submitted as a Turn and the Model's reply follows. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the reference under `tests/fixtures/background/`. The test compares the screen after the delay, not the second of the tick.
- [ ] AC7 Given two consecutive wake-ups whose calls set `noop` true, then the shell shows the two ticks as the recording shows them (the reference collapses consecutive no-op ticks into one row), and a call with `noop` false breaks the run. Verify: an AS2 test on conhost against the same recording as AC6, which runs two no-op ticks and then one with `noop` false.
- [ ] AC8 Given a print run of `/loop <task>` with no interval, then the main request carries the loop's instruction text (Ryuzi's own wording, ADR 0025 and ADR 0079: it is a bundled prompt), and that text carries these facts: the user's `<task>`, that ScheduleWakeup picks the delay of the next tick, that the same task is passed as `prompt`, and that `stop` ends the loop. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`. The test asserts each fact; the words are not compared.
- [ ] AC9 Given a print run of `/loop` with the interval syntax the recording shows and a task, then the Model is told to create a recurring job with CronCreate for that interval and task, and the result and the stop hint follow the recording. Verify: an AS3 test against the same recording as AC8.
- [ ] AC10 Given `RYUZI_LOOP_KEEPALIVE` and `RYUZI_LOOP_PERSISTENT` set as the recording sets the reference's `CLAUDE_CODE_LOOP_KEEPALIVE` and `CLAUDE_CODE_LOOP_PERSISTENT`, then Ryuzi shows the difference the recording shows for each (ADR 0004). Verify: an AS3 test against the same recording as AC8. A variable whose effect the harness cannot show within a run, such as one that acts across restarts or after the loop's maximum duration (the result starting `Wakeup not scheduled.`), is not built here, and the ledger row's gap names it (root spec D37).
- [ ] AC11 The ledger row of R74 names its new proof and carries the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider for AC1 to AC5 and AC8 to AC10 (requests, tool results and stream records), and an AS2 test on conhost for AC6 and AC7 (the screen). The tool names, input members and types, and the short functional result texts match the recording word for word. Descriptions, the loop's instruction text and the guidance after a result's first sentence are compared by the facts they carry (ADR 0025, ADR 0079).

## Edge cases to pin

- A `delaySeconds` of exactly 60 and of exactly 3600 is not clamped.
- A call with `stop` true and also a `delaySeconds` ignores the other members.

## Scope

Owns: scheduling-loop, and the state and proof of the ledger row of R74.
Touches shared: the tool table, the print tool-list pin `OFFERED`, and the slash-command list (one entry, `/loop`).
Out of scope: the Cron tools (33), the `proactive` alias of `/loop` (F03's note puts it with the command; the family's surface list does not name it), the `/loop` menu description (F03), and the refusal that CronCreate and ScheduleWakeup share when the Session may not schedule (not reachable in the harness).

## Hints (may be stale)

- The reference's tool is in `chunk-706v46py.js` (`name:Na`, `isEnabled(){return!0}`, `shouldDefer:!1`). The delay bounds and the result texts are in the same module.
- The surface list cites `chunk-0mvcjxqh.js` for `/loop`, which is a path-resolution check and not the command. The bundled command's own module is not cited; find it from the tool's search hint.
- Record only through the measurement harness (print mode and a terminal, on loopback; its rules are in its `TASK-HEADER.md`). The AS2 recording lasts several minutes, because the shortest delay is 60 seconds.
- `crates/ryuzi-engine/src/adapters/output/anthropic.rs` already maps the tool's name. Existing tests that pin the offered list (`OFFERED` and `SHELL_OFFERED` in `apps/cli/tests/common/mod.rs`) gain `ScheduleWakeup`.
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
