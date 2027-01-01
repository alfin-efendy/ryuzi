---
id: f12-background-and-delegated-work/134
type: story
title: "Small recorded differences of delegated work are closed"
status: ready-for-agent
blocked_by: []
covers: [R8, R10, R18, R22, R36, R71, R78, R80]
areas: [subagents/small-differences]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 134: Small recorded differences of delegated work are closed

## Outcome

The rows of stopped and failed sub-agents, the listing of agents, the workflow panel and `/batch` behave in the details as recorded. Demo path: let a background sub-agent fail and see its row go after 30 seconds.

## Why

Each point is recorded or read and small, and none has a ticket. Spec: f12-background-and-delegated-work R8, R10, R18, R22, R36, R71, R78, R80.

- R8: a failed row goes after 30 s, and `/clear` during a Turn waits for it and leaves a stopped row in place (`tests/fixtures/background/subagent-row-ends-120x40.json`, failed-lasts-run-1, stopped-clear-run-1 and stopped-clear-run-2).
- R10: `statusline-setup` sends its request to the Sonnet Model, where Ryuzi takes the Session's (`tests/fixtures/background/subagent-types-print.json`).
- R18: ListAgents offers the member `cursor` and pages nothing.
- R22: 2.1.345 "Improved costs behind an `ANTHROPIC_BASE_URL` proxy: status lines of subagents now use far fewer tokens". Ryuzi sends the whole conversation for the label there, as 2.1.337 did (chunk-48dbct1s.js, `ugn`).
- R36: 2.1.346 "Changed results of background MCP tools over 50,000 characters to be saved to a file, to use less context; a tool can raise this with `anthropic/maxResultSizeChars`". Ryuzi cuts the answer of a moved call at 100,000 characters and saves it from there on (`RESULT_MOST` in `crates/ryuzi-engine/src/application/tools/mcp_task.rs`).
- R71: the keys `j`, `k` and Space, the stacked layout of a narrow terminal, and the row `1 skill available` after a save (`tests/fixtures/background/workflow-panel-actions-120x40.json`).
- R78: the init record lists no `batch`, and a scheduled job's `/batch` is sent as plain text.
- R80: a leading slash in the `skill` of the Skill tool (`tests/fixtures/background/workflow-commands-print.json`, p-skill-slash and p-skill-allow-slash).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when 60 sub-agents and Sessions are listed and the cursor is followed, when a background sub-agent runs for 40 s behind a base URL of the user's own, when `/workflows` is opened at 60 columns and 20 rows and `j`, `k` and Space are pressed, when a job's prompt is `/batch <task>`, and when a call to a tool server that moved to the background answers with 50,000, 50,001 and 120,000 characters, with and without `anthropic/maxResultSizeChars` 80000 in the tool's `_meta`, then the listing, the label's request, the screens, the job's request, the notifications of the calls and the saved files are recorded. Verify: the new fixture tests/fixtures/background/delegated-work-details-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a failed sub-agent, then its row goes after 30 s. Given `/clear` while a Turn runs, then it waits for the Turn and the stopped row stays as recorded. Verify: tests compare the three runs on a controlled clock.
- [ ] AC3 Given a sub-agent of the type `statusline-setup`, then its request goes to the Sonnet family's Model of the Provider by the rule of ADR 0099, unless the call, a variable or a file says otherwise. Verify: a test compares types-fg.
- [ ] AC4 Given more agents than one page holds, then ListAgents ends with the recorded line and its `cursor` gives the next page, and an old or unknown cursor is refused as recorded. Verify: tests compare the fixture.
- [ ] AC5 Given a base URL of the user's own, then the label of a sub-agent's row is asked with the short request and not with its conversation. Verify: a test compares the size and the members of the request.
- [ ] AC6 Given the workflow panel, then the three keys act and a narrow or short terminal stacks the phases over the agents as recorded, and a save draws `1 skill available`. Verify: tests compare the fixtures.
- [ ] AC7 Given print mode's init record, then `slash_commands` and `skills` list `batch`. Given a job whose prompt is `/batch <task>`, then it is expanded as a typed one. Given `/<name>` in the Skill tool's `skill`, then it is taken or refused as recorded. Verify: a test per point.
- [ ] AC8 Given a moved call whose answer is over the recorded limit, then the whole answer is in a file, the notification holds the recorded part of it and names the file, and an answer up to the limit stands in the notification whole. A tool whose `_meta` names a higher number has that limit. Verify: a test per size compares the fixture, in place of the sizes that `a_moved_calls_long_answer_is_cut_and_saved_whole` pins today.
- [ ] AC9 The ledger rows of R8, R10, R18, R22, R36, R71, R78 and R80 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out. Print mode's points are observed at AS3.

## Edge cases to pin

- A pointer on a failed row as it goes.
- A Provider without a Sonnet family: the Session's Model, as for a family's name.
- Once `RYUZI_EXTRA_BODY` exists (f04-provider-access-and-models/24), the request for a sub-agent's label and the one that names a `--bg` Session send its `inference_geo`, and they go to the Session's Model where the helper Model is Claude Haiku 4.5 (2.1.354).

## Scope

Owns: subagents/small-differences.
Touches shared: the footer's list of agents, the workflow panel and the init record.
Out of scope: the row of a sub-agent that TaskStop stopped (104); the extra body itself (f04-provider-access-and-models/24); the limit of a result that did not move (f11-peer-and-control-protocols/52); whether 2.1.358 still has the aliases `/peers` and `/bashes` (f03-command-and-mention-discovery/03).

## Open questions

None.
