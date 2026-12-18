---
id: f02-terminal-interaction/31
type: story
title: "/statusline sets up the status line and subagentStatusLine draws a line for each sub-agent"
status: draft               # waits for the answers to the open questions
blocked_by: [30]
covers: [R28, R29]
areas: [statusline/setup-and-subagent]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: /statusline sets up the status line and subagentStatusLine draws a line for each sub-agent

## Outcome

`/statusline` sets up the status line from the user's shell prompt through a delegated setup that edits the user settings. `subagentStatusLine` draws a custom status line for each sub-agent row of the agent panel. Demo path: Run `/statusline` and see the Model asked to start the `statusline-setup` agent, and set `subagentStatusLine` with a background sub-agent in the agent panel.

## Why

R28 is unmeasured: nothing records the setup that `/statusline` starts; Ryuzi lists it and does nothing on Enter. R29 is unmeasured: nothing records `subagentStatusLine`, and Ryuzi has none. The delegated setup runs a sub-agent, which F12 owns. Spec: f02-terminal-interaction R28, R29.

## Interfaces

Consumes (exists at this ticket's base):
- The `statusLine` setting read as `{"type":"command","command":<string>,"padding":<number>,"refreshInterval":<number of at least 1>,"hideVimModeIndicator":<boolean>}` (from 30)
- The `Agent` tool and its call with `subagent_type` (existing, `crates/ryuzi-engine/src/application/tools/agent.rs`)
- The built-in agent type `statusline-setup`: not at this ticket's base, delivered by f12-background-and-delegated-work ticket 03 (R10 of that spec)
- The agent panel with a row for each background sub-agent: not at this ticket's base, delivered by f12-background-and-delegated-work tickets 07 and 08 (R4, R8 of that spec)
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/statusline` is recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder, in three launches: `/statusline` with no argument, `/statusline <text>` with the text `use my prompt`, and `/statusline` in safe mode (`--safe-mode`). Each launch records the user message that the command adds to the main request, the tool rules it grants, and what the screen shows. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R28: Given each launch of the AC1 fixture, then Ryuzi adds the same user message, outside safe mode `Create an Agent with subagent_type "statusline-setup" and the prompt "<text>"` with the text `Configure my statusLine from my shell PS1 configuration` when none is given, grants the tools `Agent`, `Read(~/**)` and `Edit(~/.ryuzi/settings.json)` for that Turn, and in safe mode adds a message that has the recorded effect: it tells the user that `/statusline` is unavailable in safe mode, and runs no agent and edits no file. Verify: a test at the AS2 seam with the mock Provider compares the AC1 fixture. The functional part is compared word for word, and the longer prose of the safe-mode message by the facts it carries (ADR 0025).
- [ ] AC3 The reference's `subagentStatusLine` is recorded as a new fixture under `tests/fixtures/terminal/`: a command that writes its stdin to a file of the workspace and prints one JSON line `{"id":<task id>,"content":<text>}` for each task of its stdin, with two background sub-agents held by the mock Provider, and with a command that prints a line that is not JSON. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, it holds the files the command wrote, and the pull request names the case file and the evidence id.
- [ ] AC4 R29: Given the AC3 fixture, then Ryuzi runs the command with the recorded stdin (the base members, `columns` and the `tasks` with their recorded members), draws each `content` on the row of its sub-agent in the agent panel as recorded, runs it again after the recorded delays, and ignores a line that is not valid JSON as recorded. Verify: a test at the AS2 seam compares the AC3 fixture at 120x40 and compares the stdin member by member.
- [ ] AC5 The ledger rows of R28 and R29 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the rows, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- `/statusline` is a prompt command: it sends a message to the Model and does not run the setup itself (chunk-apeq4vjx.js, name `statusline`). It is not offered in print mode.
- The tool rules are `Agent`, `Read(~/**)` and `Edit(~/.claude/settings.json)` in the reference. Ryuzi's user settings file is `~/.ryuzi/settings.json` (ADR 0004), and Ryuzi never reads or edits `~/.claude` (ADR 0001).
- The `statusline-setup` agent's system prompt is longer prose that goes to the Provider. It is Ryuzi's own wording to the same behaviour (ADR 0025) and belongs to the agent type's ticket in f12. The tool names, the input keys and the rule syntax above stay as the reference has them.
- `subagentStatusLine` is `{"type":"command","command":<string>}`. Its command runs again 300 ms after the first draw and every 5000 ms, receives `columns` and a `tasks` list (each with `id`, `name`, `type`, `agentType`, `status`, `description`, `label`, `startTime`, `model`, `effort`, `contextWindowSize` and the token count), prints one JSON line `{"id","content"}` per row, and is skipped when the workspace is not trusted (chunk-7efwbsvy.js, `VMe`, `Xht`, `GMe`).

## Scope

Owns: statusline/setup-and-subagent.
Touches shared: none.
Out of scope: The status line itself (30) and the agent panel (F12).

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. A `subagentStatusLine` command starts a shell, which the harness's sandbox cannot run: that case is written and checked up to the shell, and then run outside the sandbox, as the section "Cases in which the comparator itself starts a shell" of that file says. The `/statusline` launches start no shell. The harness launches the reference at 120x40.

## Open questions

- R28 and R29 consume things that other tickets of another spec deliver: the `statusline-setup` agent type (f12 ticket 03) and the agent panel's rows (f12 tickets 07 and 08). Waiting for the answer of the orchestrator on whether this ticket waits for them.
- The reference warns that `subagentStatusLine` "is deprecated in favor of mods and will stop working in a future release" (chunk-de30x3em.js). Ryuzi has no mods. Does Ryuzi show this notice, with other words, or none? Waiting for the answer (a deliberate difference).
