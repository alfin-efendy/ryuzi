---
id: f12-background-and-delegated-work/108
type: story
title: "stream-json tells of workflows, moved calls and long commands"
status: ready-for-agent
blocked_by: []
covers: [R34, R36, R66]
areas: [print/task-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 108: stream-json tells of workflows, moved calls and long commands

## Outcome

A program that reads stream-json sees a workflow start, make progress and end, sees a tool server's call that moved to the background, and gets a sign of life while a command runs. Demo path: run `ryuzi -p --output-format stream-json --verbose` with a prompt that starts a workflow, and read its `task_started` record.

## Why

Print mode's stream holds no task record of a workflow and none of a moved call: no code writes `workflow_progress` or `workflow_name`. The recordings hold them. The record shapes are F01's subject, and no ticket of F01 builds these. Spec: f12-background-and-delegated-work R34, R36, R66.

- A workflow: `background_tasks_changed`, `task_started` with `workflow_name` and the script as `prompt`, `task_progress` with `workflow_progress`, `task_updated` and `task_notification` (`tests/fixtures/background/workflow-inline-print.json`, `tests/fixtures/background/workflow-agents-print.json`, `tests/fixtures/background/workflow-names-print.json`).
- A moved call to a tool server: the same records with `mcp_task`, and `task_progress` for the server's own progress (`tests/fixtures/background/bg-mcp-task-print.json`, `tests/fixtures/background/mcp-move-servers-print.json`).
- A Bash command that runs in the foreground: `task_started` when it starts and a `tool_progress` record every 30 s (`tests/fixtures/background/bg-switch-auto-print.json`). Ryuzi writes `task_started` at the move and no `tool_progress`.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when one workflow of two agents, one moved call and one command of 70 s run in stream-json, then their records are recorded again. Verify: the new fixture tests/fixtures/background/task-records-358-print.json exists and names 2.1.358, and its text lists each member that differs from the recordings above. Where they differ, the new one counts.
- [ ] AC2 Given a workflow run, then the stream holds its records with their members in the recorded order from the launch to the end, for a run that completes, fails and is stopped by TaskStop. Verify: a test per case compares the records after the normalizations of the fixtures.
- [ ] AC3 Given a running workflow, then `task_progress` carries `workflow_progress` with each phase and agent as recorded: label, phase, state, attempt, Model and tokens. A prompt preview holds no credential that the Session knows (ADR 0054). Verify: a test compares workflow-agents-print.json.
- [ ] AC4 Given a call that moved to the background, then its records are written at the move, at the server's progress and at its end, also when it is stopped at the end of the run. Verify: a test compares bg-mcp-task-print.json and the cases stdio-late of `tests/fixtures/background/mcp-move-trouble-print.json` and stdio-beside of `tests/fixtures/background/mcp-move-servers-print.json`.
- [ ] AC5 Given a Bash command in the foreground, then `task_started` is written as it starts and `tool_progress` every 30 s until it ends or moves, and a command that ends before 30 s writes no `tool_progress`. Verify: a test on a controlled clock compares bg-switch-auto-print.json.
- [ ] AC6 Given `--output-format json` or text, then the output stays as it is today. Verify: the existing tests of both formats stay green.
- [ ] AC7 The ledger rows of R34, R36 and R66 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS1 and AS3 of the root spec: the executable in print mode with a fresh profile, its stream and the requests to the mock Provider.

## Edge cases to pin

- A workflow that starts a child workflow.
- A run that is resumed under its run ID: a new Task, one set of records.
- An isolated agent's row carries `isolation` `worktree`.

## Scope

Owns: print/task-records.
Touches shared: the record writer in `apps/cli/src/adapters/input/print/records.rs`.
Out of scope: the records of a background sub-agent's own commands (f01-cli-and-print/36); control requests for tasks (f11-peer-and-control-protocols/42); the shell, which writes no stream.

## Open questions

None.
