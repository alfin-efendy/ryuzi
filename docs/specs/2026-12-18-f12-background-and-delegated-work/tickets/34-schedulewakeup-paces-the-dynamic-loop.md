---
id: f12-background-and-delegated-work/34
type: story
title: "ScheduleWakeup paces the dynamic /loop"
status: ready-for-agent
blocked_by: [33]
covers: [R74]
areas: [scheduling-loop]
size: M
risk: high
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

- [ ] AC1 Offer ScheduleWakeup between Read and Skill with optional delaySeconds (number), reason and prompt (strings), stop and noop (booleans). Compare the purpose, delay bounds, loop input, stop and unchanged tick facts. Verify: AS3 against `subagent-offer-print.json` expected.toolDefinitions.ScheduleWakeup and `chunk-706v46py.js` name:Na and input schema.
- [ ] AC2 Given a call with `delaySeconds` 120, a `reason` and a `prompt`, then the call is neither asked about nor denied in print mode, and its result starts with `Next wakeup scheduled for <time> (in 120s)`. The text after that first sentence is guidance and is Ryuzi's own wording. It carries two facts: the Model ends its turn, and it is called again when the wake-up fires or a task notification arrives. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`. `<time>` is the recording's normalized value.
- [ ] AC3 Given `delaySeconds` 5, then the call schedules 60 seconds and the result names the clamped value with the recorded clamp note. Given `delaySeconds` 7200, then it schedules 3600 seconds, with the clamp note. Verify: an AS3 test against the same recording as AC2.
- [ ] AC4 Schedule a wake-up and stop it. Repeat with none pending. Check cancellation count and guidance that CronDelete cancels fixed jobs separately. Verify: AS3 against wakeup-print.json and `chunk-706v46py.js` cancelledWakeups. Compare the functional prefix exactly and the guidance by fact.
- [ ] AC5 Given stop absent or false and one of delaySeconds, reason or prompt missing (`chunk-706v46py.js` call checks delaySeconds and reason before prompt), then the call fails with the recorded error and schedules nothing. Verify: an AS3 test against the same recording as AC2.
- [ ] AC6 Given a shell in which the Model scheduled a wake-up of 60 seconds with `prompt` `check the build`, when the 60 seconds are over and the shell is idle, then `check the build` is submitted as a Turn and the Model's reply follows. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the reference under `tests/fixtures/background/`. Compare the screen after the delay with tolerance for scheduling.
- [ ] AC7 Given two consecutive wake-ups whose calls set `noop` true, then the shell shows the two ticks as the recording shows them (the reference collapses consecutive no-op ticks into one row), and a call with `noop` false breaks the run. Verify: an AS2 test on conhost against the same recording as AC6, which runs two no-op ticks and then one with `noop` false.
- [ ] AC8 Given a print run of `/loop <task>` with no interval, then the main request carries the loop's instruction text (Ryuzi's own wording, ADR 0025 and ADR 0079: it is a bundled prompt), and that text carries these facts: the user's `<task>`, that ScheduleWakeup picks the delay of the next tick, that the same task is passed as `prompt`, and that `stop` ends the loop. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`. The test asserts each fact.
- [ ] AC9 Given a print run of `/loop` with the interval syntax the recording shows and a task, then the Model is told to create a recurring job with CronCreate for that interval and task, and the result and the stop hint follow the recording. Verify: an AS3 test against the same recording as AC8.
- [ ] AC10 Given `RYUZI_LOOP_KEEPALIVE` and `RYUZI_LOOP_PERSISTENT` set as the recording sets the reference's `CLAUDE_CODE_LOOP_KEEPALIVE` and `CLAUDE_CODE_LOOP_PERSISTENT`, then Ryuzi shows the difference the recording shows for each (ADR 0004). Verify: an AS3 test against the same recording as AC8. A variable whose effect the harness cannot show within a run, such as one that acts across restarts or after the loop's maximum duration (the result starting `Wakeup not scheduled.`), is not built here, and the ledger row's gap names it (root spec D37).
- [ ] AC11 Name 34 on R74. Keep any unobserved switches, F03 discovery or F05 Turn gaps explicit. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Use wakeup-print.json for AC2–5 including separate missing-member calls, loop-120x40.json for AC6–7 and loop-print.json for AC8–10. Supply prompt and reason on every normal scheduling call. For three successive ticks use 60-second delays, step waits above each delay and a case timeout of 600 seconds. End with stop. Compare loop guidance by task, delay, repeat and cancellation facts.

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
- Compare the bundled prompt by its effect on the Model, including the choice between recurring and dynamic scheduling.
- Record only through the measurement harness (print mode and a terminal, on loopback; its rules are in its `TASK-HEADER.md`). The AS2 recording lasts several minutes, because the shortest delay is 60 seconds.
- `crates/ryuzi-engine/src/adapters/output/anthropic.rs` already maps the tool's name. Existing tests that pin the offered list (`OFFERED` and `SHELL_OFFERED` in `apps/cli/tests/common/mod.rs`) gain `ScheduleWakeup`.
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
