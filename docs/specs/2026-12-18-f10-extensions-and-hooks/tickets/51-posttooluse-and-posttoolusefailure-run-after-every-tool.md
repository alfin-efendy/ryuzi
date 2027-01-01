---
id: f10-extensions-and-hooks/51
type: story
title: "PostToolUse and PostToolUseFailure run after every tool"
status: ready-for-agent
blocked_by: []
covers: [R6]
areas: [hooks/post-tool-coverage]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 51: PostToolUse and PostToolUseFailure run after every tool

## Outcome

A PostToolUse hook runs after each tool that ended well and a PostToolUseFailure hook after each that failed, and what they block reaches the next request. Demo path: print a turn that calls a tool server's tool with a PostToolUse hook and read the hook log.

## Why

Three limits of Ryuzi are not the reference's. ADR 0046 (2026-12-17) records them as open points, not as a difference that was chosen. Spec: f10-extensions-and-hooks R6.

- PostToolUse runs after Bash, Write, Edit, Read, Glob, Grep and NotebookEdit only, and in a sub-agent after Bash only.
- PostToolUseFailure runs after a failed Bash call only. The recording `tests/fixtures/extensions/posttooluse-and-posttoolusefailure-read-print.json`, which no test names, shows it after a Read of a missing file.
- Exit 2 reaches the Model after Bash only, and `decision` `block` with its `reason` is not read. The reference's description knows no such limit: "Exit code 2 - show stderr to model immediately" (chunk-j0xdkw92.js).

The changelog changed one input since 2.1.337. A PostToolUse hook gets "little or no output from a command with `sleep` that moves to the background" (2.1.349), and "an empty success, with no output" for a command that moves because its sub-agent got a message (2.1.352). The second does not happen in `claude -p`.

## Interfaces

Consumes (exists at this ticket's base):
- The PostToolUse and PostToolUseFailure command hooks, their input and the note that follows a round's results (existing, ADR 0046).
- The mock tool server of `apps/cli/tests/common/mcp_peer.rs`, and the tools Agent, Skill, WebFetch, TaskCreate and Monitor (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when a PostToolUse and a PostToolUseFailure hook log their input, then these cases are recorded with the request that follows: a tool server's tool, a foreground Agent call, Skill, WebFetch of a loopback page, TaskCreate and Monitor; a sub-agent's Write and Edit; a Read of a missing file, an Edit whose old text is not there, a tool server's error and a Bash call that timed out; a hook that exits with 2 and one that prints `{"decision":"block","reason":"R"}`, each after Write and after the failed Read; and a Bash command that moves to the background at its timeout, with and without `sleep`. One more case runs in the shell at 120x40: a sub-agent's command of over a minute, which moves when the sub-agent gets a message. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixtures tests/fixtures/extensions/post-tool-hooks-every-tool-print.json and tests/fixtures/extensions/post-tool-hooks-moved-command-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given a completed call of each of those tools, then PostToolUse runs once with the recorded `tool_response`, and a matcher selects it by the tool's name. Verify: a test at AS1 for each tool compares the fixture.
- [ ] AC3 Given a call inside a sub-agent, then the same hooks run as for the main conversation. Verify: a test at AS1 compares the Write and the Edit of the fixture.
- [ ] AC4 Given a call that failed, then PostToolUseFailure runs with the recorded `error` and `is_interrupt`, for each tool of the fixture and for the case of `tests/fixtures/extensions/posttooluse-and-posttoolusefailure-read-print.json`. Verify: a test at AS1 names both fixtures.
- [ ] AC5 Given a hook of either event that exits with 2 with a stderr text, or answers with `decision` `block`, then the next request carries the recorded text after the round's results, for every tool, and the result of the call stays as it is. Verify: a test at AS1 for each case compares the fixture.
- [ ] AC6 Given a command that moved to the background, then `tool_response` is the recorded one, with empty output where the fixture has it empty. Verify: a test at AS1 compares the two commands of the print run and one at AS2 the command of the sub-agent. Where the new fixture differs from `tests/fixtures/background/background-task-read-print.json`, the new one counts.
- [ ] AC7 ADR 0046 has an amendment that takes back the three limits. Of a moved command it says: a command that its `sleep` or a message to its sub-agent moved to the background gives PostToolUse little or no output, as version 2.1.358 does. Verify: read the ADR, and `make docs-check` passes.
- [ ] AC8 The ledger row of R6 cites the new fixture and tests and loses the three limits and the moved command from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the hook's stdin and the next request. AS2 on conhost for the command of a sub-agent that a message moves. The prefixes `PostToolUse:{tool} hook additional context:` and `hook blocking error` are compared as recorded (ADR 0046).

## Edge cases to pin

- A refused call runs neither event, as today.
- After how long a message moves a sub-agent's command is f12-background-and-delegated-work/104's. This ticket compares only what the hook then gets.
- A failed call stays an error whatever a hook answers (06 holds the rewrite of its output).
- `WebSearch` needs the Provider's own search, which the mock does not have. Its `tool_response` keeps Ryuzi's own form, and the ledger says so.

## Scope

Owns: hooks/post-tool-coverage.
Touches shared: the tool loop in `crates/ryuzi-engine/src/application/tools/turn_loop.rs`, where the hooks of a call are prepared and run.
Out of scope: `updatedToolOutput`, `additionalContext` of PostToolUseFailure and PostToolBatch (06), and the common keys `systemMessage` and `continue` (49).

## Hints (may be stale)

The list of tools stands in `run` of `crates/ryuzi-engine/src/adapters/output/hooks.rs` (`post_tool`), and `post_note` limits exit 2 to Bash.

## Open questions

None.
