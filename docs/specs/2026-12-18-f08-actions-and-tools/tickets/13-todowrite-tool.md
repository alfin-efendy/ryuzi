---
id: f08-actions-and-tools/13
type: story
title: "TodoWrite replaces the checklist where its gates allow"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [tools/todo-write]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: TodoWrite replaces the checklist where its gates allow

## Outcome

The TodoWrite tool replaces the Session's checklist of `todos`. It is offered, as a deferred tool, in place of the four task tools when `RYUZI_ENABLE_TASKS` is `false`, where `RYUZI_ENABLE_TODO_TOOLS` and the Model allow. The shell draws nothing for it, as the reference does. `RYUZI_TODO_REMINDER_MODE` and `todoFeatureEnabled` are read as recorded. Demo path: with `RYUZI_ENABLE_TASKS=false`, load TodoWrite through `ToolSearch`, call it twice, and compare the results, the requests and the screen with the recordings.

## Why

Two recordings exist: `tests/fixtures/selection/task-tools-offer-by-model.json` records the gates for four Models and the schema, and `tests/fixtures/terminal/todo-write-list-120x40.json` records two calls in the shell, the results, the journal records and a screen that shows no checklist. They do not cover other gates, a wrong input, `todoFeatureEnabled` or the reminder. Ryuzi does not offer TodoWrite. Spec: f08-actions-and-tools R21.

## Interfaces

Consumes (exists at this ticket's base):
- The offer of the four task tools by Model and by `RYUZI_ENABLE_TASKS` and `RYUZI_ENABLE_TODO_TOOLS` (existing).
- The announcement of deferred tools and their loading through `ToolSearch`, ADR 0058 (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's TodoWrite is recorded as fixtures beside the two existing ones, with the harness of `stock/TASK-HEADER.md`. The cases are (a) `CLAUDE_CODE_ENABLE_TASKS=false` with each of `claude-sonnet-4-6`, `claude-opus-5-5` and `gpt-4o`, and `CLAUDE_CODE_ENABLE_TODO_TOOLS` unset, `true` and `false`, in print mode; (b) a call with an empty `content`, an empty `activeForm`, a `status` outside the three values, and no `todos`; (c) a Session that calls TodoWrite once and then goes twenty or more assistant turns without a call, with `CLAUDE_CODE_TODO_REMINDER_MODE` unset and `off`; (d) the keys of `todo-write-list-120x40.json` with `"todoFeatureEnabled": false` in the user settings. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each case of (a), then TodoWrite is offered or not as recorded. It is never offered together with the four task tools. A Model whose name is not a Claude name is decided as the recording of `gpt-4o` decides it. Verify: a test at the print seam compares the fixtures, setting `RYUZI_ENABLE_TASKS` and `RYUZI_ENABLE_TODO_TOOLS`.
- [ ] AC3 Given a call with `todos`, then the tool result is the confirmation `Todos have been modified successfully.` followed by one space and a guidance sentence of 121 characters, and the schema's keys, JSON types and `status` values equal the recording. The guidance sentence is Ryuzi's own wording of the recorded length, telling the Model to keep using the checklist and to go on with its current tasks (ADR 0025, ADR 0079). The Session journal's `toolUseResult` holds `oldTodos` and `newTodos` as `todo-write-list-120x40.json` records, and each call of (b) gets the recorded input error. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 Given the keys of `todo-write-list-120x40.json`, with and without `todoFeatureEnabled` set to `false`, then the cell grid after each step equals the recording: no checklist and no Ctrl+T hint is drawn, and Ctrl+T leaves the screen unchanged. Verify: a test at the shell seam compares the fixtures.
- [ ] AC5 Given case (c), then the request after the tenth silent turn carries the reminder with the checklist and its item count as recorded, a second reminder follows only after ten more turns, and with `RYUZI_TODO_REMINDER_MODE=off` none is sent. The reminder's words are Ryuzi's own, compared by the facts they carry (ADR 0025, ADR 0079). Verify: a test at the print seam compares the fixtures.
- [ ] AC6 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out. A recording sets the reference's variable names (`CLAUDE_CODE_...`); a Ryuzi test sets the `RYUZI_...` name (ADR 0004).

## Edge cases to pin

- By the reference's code, TodoWrite is offered when the four task tools are off and the Model is one of the fifteen families the task tools list names, or `CLAUDE_CODE_ENABLE_TODO_TOOLS` is `true`. The recordings of (a) decide each combination.
- The reference's setting `todoFeatureEnabled` is read nowhere except in the settings code (it is in the settings list and the `/config` panel). If the recording of (d) shows no difference, Ryuzi reads the setting and does nothing more with it.

## Scope

Owns: tools/todo-write, including the checklist of a Session and the reminder `RYUZI_TODO_REMINDER_MODE` controls.
Touches shared: the tool registry (one entry), and the gate that offers the four task tools by Model and by switch (F12's tools; its offer of the four task tools does not change).
Out of scope: the task tools (F12), the reminder for the task tools, and the silent-turn reminder (f05-turns-and-streaming 22). An ADR 0059 rule for TodoWrite and a non-Claude Model is not decided here: the recording decides.

## Hints (may be stale)

The gate of the four task tools is `crates/ryuzi-engine/src/application/tools/tasks.rs` (`switches`, `enabled_for`). Its comment on `print-opus-todo-tools-tasks-off` says Ryuzi offers neither family there. The reference's tool is in `chunk-706v46py.js` (`isEnabled`, `mapToolResultToToolResultBlockParam`), its gate `dwe` and its reminder `JVi` are in `chunk-apeq4vjx.js`, and the task switch `bQ` is in `chunk-jr9323wy.js`.

## Open questions

None.
