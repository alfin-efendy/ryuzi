---
id: f11-peer-and-control-protocols/42
type: story
title: "The client controls tasks over the control protocol"
status: ready-for-agent
blocked_by: [02]
covers: [R51]
areas: [control/tasks]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: The client controls tasks over the control protocol

## Outcome

The client stops a task, reads a task's output and sends running foreground work to the background over the control protocol, and `start_shell_task` is answered as the reference answers it with no cloud worker attached. Demo path: run a stream-json print run in which the mock Provider calls Bash with `run_in_background`, take the `task_id` from the `task_started` record, write `get_task_output` with it and read the reply.

## Why

Nothing records the task requests. Spec: f11-peer-and-control-protocols R51.

The reference answers `start_shell_task` only on a cloud worker on Linux with Bash (`chunk-9p64a4yc.js`, the request's description). Its handler runs only when `vUo` holds, and `vUo` needs Linux (`chunk-jweyq8hm.js`, `chunk-bdpdg51v.js`). Any other run takes the path of a request nobody answers. The spec's rule on requests that only a host can answer applies: Ryuzi answers as the reference does with no host attached and builds no cloud worker (ADR 0076).

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response` that carries the request's `request_id`; a handler is registered there for a subtype and never writes a reply itself (from 02).
- Background Bash tasks with their `task_started` record, their output file and TaskStop (existing: `apps/cli/tests/tool_loop.rs::bg_start_print`, `apps/cli/tests/tool_loop.rs::background_task_read_print` and `apps/cli/tests/tool_loop.rs::bk_stop_print`; R27 and R29 of f12-background-and-delegated-work are delivered).
- The shell's Ctrl+B move of a running foreground command to the background (existing: `apps/cli/src/adapters/input/tui/conversation/running.rs`, `MOVE_HINT`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's replies to `stop_task`, `get_task_output`, `background_tasks` and `start_shell_task` are recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The probe harness writes the whole stdin at once and closes it, and a task's id is not known before the run, so each recorded request is one that needs no live task: `stop_task` and `get_task_output` with a `task_id` no task has and with a `task_id` that is not a string, `background_tasks` with no foreground task and with a `tool_use_id` that matches none, and `start_shell_task` with `command` set. No case starts a shell, so none needs the run outside the sandbox. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each request of AC1, then the reply equals the recording: its `subtype`, its `request_id` and, for an `error`, its `error` text and `error_code`. A `start_shell_task` request gets the recorded refusal and starts no task. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a task that a Bash call with `run_in_background` started, running or ended, when the client writes `get_task_output` with its `task_id`, then the reply is `success` with `output`, `total_bytes` and `truncated`. `output` is the last 8,192 bytes of the task's output file, or the whole file when it is smaller. `total_bytes` is the file's size, and `truncated` is `true` when `output` is shorter than the file (`chunk-gd9fr95y.js`, the `get_task_output` handler; `chunk-7667f2b3.js`, `ufn`; `chunk-vf46yjxp.js`, `H5`). The harness cannot record this case, so the source decides. Verify: a test at AS1 that reads the `task_id` from the `task_started` record, with one output under 8,192 bytes and one of 10,000 bytes.
- [ ] AC4 Given a running task, when the client writes `stop_task` with its `task_id`, then the reply is `success` with an empty `response` object and the task no longer runs. Given a running foreground Bash command, when the client writes `background_tasks` without `tool_use_id`, then the reply is `success` with an empty `response` object and the call returns its "running in the background" result at once. With the `tool_use_id` of that call the `response` is `{"backgrounded":true}`, and with an id that matches no foreground task it is `{"backgrounded":false}` (`chunk-gd9fr95y.js`, the `stop_task` and `background_tasks` handlers). The harness cannot record these cases, so the source decides. Verify: a test at AS1 for each request.
- [ ] AC5 The ledger row of R51 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it. A Ryuzi test may wait for the `task_started` record before it writes the next line, which the probe harness cannot do.

## Edge cases to pin

- `get_task_output` for a Monitor task: the reference accepts "a shell or Monitor task of this session" (`chunk-9p64a4yc.js`).
- `stop_task` for a task that has ended.

## Scope

Owns: control/tasks.
Touches shared: none.
Out of scope:
- What a task is (F12).
- The members `liveReply`, `follow`, `after` and `before` of `get_task_output`: they serve a Remote Control session (R58, ADR 0076).
- A cloud worker's `start_shell_task` (R58, ADR 0076).

## Hints (may be stale)

- The handlers of `stop_task`, `background_tasks` and `get_task_output` are in `chunk-gd9fr95y.js`. The reference's `send_task_message` sits beside them; it has no surface row in this family.

## Open questions

None.
