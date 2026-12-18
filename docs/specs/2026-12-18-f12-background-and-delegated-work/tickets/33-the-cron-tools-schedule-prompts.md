---
id: f12-background-and-delegated-work/33
type: story
title: "The Cron tools schedule prompts"
status: ready-for-agent
blocked_by: []
covers: [R73]
areas: [scheduling-cron]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: The Cron tools schedule prompts

## Outcome

A Model can schedule a recurring or one-shot prompt for the Session, list the jobs and cancel one, and a job whose time comes runs its prompt as a Turn. Demo path: in print mode a Model loads the three tools through ToolSearch, calls CronCreate with a 5-field `cron` and a `prompt`, then CronList, then CronDelete with the returned id. In the shell, a one-shot job fires its prompt at its minute.

## Why

The open work of R73. Spec: f12-background-and-delegated-work R73.

## Interfaces

Consumes (exists at this ticket's base):
- The deferred-tool path: the announcement of deferred tools in the environment text, and ToolSearch loading them (existing, ADR 0058).
- The Turn that a notification starts after the launching Turn (existing, ADR 0072), which is the way a prompt reaches the Model without a user typing it.
Produces (exact, because 34 and 35 build on it):
- `CronCreate`: a deferred tool that takes the strings `cron` and `prompt` and the booleans `recurring` and `durable`.
- `CronDelete` and `CronList`: deferred tools; `CronDelete` takes the string `id`, and `CronList` takes no member.
- `the job scheduler`: a job enqueues its `prompt` as the next Turn when its time comes.

## Acceptance criteria

- [ ] AC1 Given a print request, then the environment text announces `CronCreate`, `CronDelete` and `CronList` once, in the deferred-tool list's alphabetical place (before `Monitor`). Given `ToolSearch` with `select:CronCreate,CronDelete,CronList`, then the three definitions are loaded: `CronCreate` with `cron` and `prompt` (strings, required) and `recurring` and `durable` (booleans, optional), `CronDelete` with `id` (string, required), and `CronList` with no member. Verify: an AS3 test with the mock Provider. The announcement is compared with `tests/fixtures/context/tool-search-select-print.json`, restricted to the tools Ryuzi offers. The definitions' member names and types are compared with a new recording of the reference under `tests/fixtures/background/`. Their descriptions are Ryuzi's own wording (ADR 0025, ADR 0079) and are not compared word for word.
- [ ] AC2 Given `ToolSearch` with the query `cron`, then the hits are `CronDelete`, `CronList` and `CronCreate`, in this order, and `+cron create` hits the three tools, as `tests/fixtures/context/tool-search-queries-print.json` records. Verify: the unit test `tool_search_queries` in `crates/ryuzi-engine/src/application/tools/tool_search.rs`, run on Ryuzi's real tool entries instead of its test data.
- [ ] AC3 Given a CronCreate call with a valid `cron`, a `prompt` and `recurring` true, then the call is neither asked about nor denied in print mode, and its result is: the sentence `Scheduled recurring job <id> (<schedule in words>).`, then the recorded note on whether the job is session-only or durable, then `Auto-expires after <N> days. Use CronDelete to cancel sooner.` Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`. `<id>`, `<schedule in words>` and `<N>` are the recording's normalized values. The result is a short functional text and is compared word for word, with ADR 0003's identity substitution.
- [ ] AC4 Given a CronCreate call with `recurring` false, then the result is `Scheduled one-shot task <id> (<schedule in words>).`, the recorded note, and `It will fire once then auto-delete.` The same recording records the result when `recurring` is left out, and Ryuzi gives that result. Verify: an AS3 test against the same recording as AC3.
- [ ] AC5 Given two jobs and then none, when CronList is called, then its result lists each job with the members the recording shows (at least its id, its schedule and its prompt), and gives the recorded text for an empty list. Verify: an AS3 test against the same recording as AC3.
- [ ] AC6 Given a job, when CronDelete is called with its `id`, then the result is the recorded success text and CronList no longer shows the job. Given an `id` that names no job, then the result is the recorded error text. Verify: an AS3 test against the same recording as AC3.
- [ ] AC7 Given a CronCreate call whose `cron` has not 5 fields, then it is refused with `Invalid cron expression '<cron>'. Expected 5 fields: M H DoM Mon DoW.` Given 50 jobs, when a 51st is created, then it is refused with `Too many scheduled jobs (max 50). Cancel one first.` Given a 5-field `cron` that matches no calendar date in the next year, then it is refused with the recorded text. Verify: an AS3 test against the same recording as AC3. The first two texts are the reference's own (`chunk-rz4hgjf2.js`); the third is the recording's.
- [ ] AC8 Given a CronCreate call with `durable` true, then the job is also written to `.ryuzi/scheduled_tasks.json` in the Workspace, with the members the recording shows for the reference's `.claude/scheduled_tasks.json` (ADR 0005), and the result's note says so. Given `durable` left out, then no file is written. Verify: an AS3 test with a temporary Workspace that reads the file back, against the same recording as AC3.
- [ ] AC9 Given `RYUZI_DISABLE_CRON` set to a true value, then the environment text does not announce the three tools and ToolSearch does not find them. Verify: an AS3 test against the same recording as AC3, which sets the reference's `CLAUDE_CODE_DISABLE_CRON` (ADR 0004: Ryuzi reads only the `RYUZI_` name, and a recording sets the reference's name).
- [ ] AC10 Given a one-shot job whose `cron` names the next minute and an idle shell, when that minute comes, then the job's `prompt` appears as a user Turn, the Model's reply follows, and CronList no longer shows the job. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the reference under `tests/fixtures/background/`. The test compares the screen after the fire minute, not the second at which the job fires.
- [ ] AC11 The ledger row of R73 names its new proof and carries the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider for AC1 to AC9 (requests, tool results and stream records), and an AS2 test on conhost for AC10 (the screen). Prose sent to the Provider follows ADR 0025 and ADR 0079: tool names, input members and types, and short functional result texts match the recording word for word, and a tool description is not compared.

## Edge cases to pin

- A job with the same prompt created twice gets two ids.
- The 51st job is refused, and deleting one makes room again.
- A `cron` with extra spaces between its fields.

## Scope

Owns: scheduling-cron, and the state and proof of the ledger row of R73.
Touches shared: the tool table and its deferred-tool test pins (three entries).
Out of scope: `/loop` and ScheduleWakeup (34), cloud routines (F14), a durable job that fires while no Session runs, the refusals that need a self-hosted runner or a teammate, and the classifier review that auto mode adds (auto mode is not offered, ADR 0025).

## Hints (may be stale)

- The reference's modules are `chunk-rz4hgjf2.js` (CronCreate), `chunk-5pzn55q5.js` (CronDelete) and `chunk-ct7s4x2p.js` (CronList). The feature flag `tengu_kairos_cron` defaults to true (`chunk-5dyagwaj.js`), so the recording needs no flag.
- Record only through the measurement harness (print mode and a terminal, on loopback; its rules are in its `TASK-HEADER.md`). Load the tools in the recording with `ToolSearch` first, as `tests/fixtures/context/tool-search-select-print.json` does for the web tools. Keep the AS2 recording running until after the fire minute.
- Register the tools in `crates/ryuzi-engine/src/application/tools.rs` (`TOOLS`, `deferred`). `crates/ryuzi-engine/src/adapters/output/anthropic.rs` already maps the names.
- `ANNOUNCEMENT` and `SHELL_ANNOUNCEMENT` in `apps/cli/tests/common/mod.rs` pin the deferred-tool list and gain the three names. `tool_search_queries` pushes Cron tools as test data, which would list each twice once the real tools exist.
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
