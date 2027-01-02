---
id: mods/10
type: story
title: "A mod stands around a tool call"
status: ready-for-agent
blocked_by: [09]
covers: [R13, R14, R17, R19]
areas: [mods/tool-call]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: A mod stands around a tool call

## Outcome

A mod reads each tool call of the main conversation before it runs. It may change the input, refuse the call, answer in its place, or change what the Model reads of the result. Demo path: run a mod that refuses `git push` with a reason, let the Model try it, and read the reason in the tool's row.

## Why

`code-modernization` adds its notes to a Read, and both published mods watch the calls. Ryuzi's own hook commands can tell of a call and cannot replace its result. Spec: mods R19, R14, R17 (`tool.call`), R13 (both examples).

## Interfaces

Consumes (exists at this ticket's base):
- the chain of hooks, in which `next(e)` runs what is beneath (from 08)
- the skipping of a hook that fails, and its `.catch` handler (from 09)
- The PreToolUse and PostToolUse commands, the permission rules and the question (existing).
Produces (exact, because 12 and 44 build on it):
- the event `tool.call` around the whole of a call: the PreToolUse commands, the permission rules and the question, the tool, the PostToolUse commands

## Acceptance criteria

- [ ] AC1 Given a mod that changes `ls` into `rm x` and a deny rule for `Bash(rm *)`, when the Model calls `ls`, then the rule refuses the call and the PreToolUse command got `rm x`. Verify: a test at AS3 with a command that writes what it got.
- [ ] AC2 Given `{ deny: 'no pushes' }`, then the tool does not run, no command and no question comes, the Model reads the reason as the tool's error, and the row shows it. Verify: a test at AS3 for the request and one at AS2 for the row.
- [ ] AC3 Given a hook that answers `{ result, text }` without `next`, then the tool does not run and the Model reads `text`. Given one that changes the answer of `next(e)`, then the Model reads the changed `text`, and the PostToolUse commands got the tool's own `tool_response`. Verify: a test at AS3.
- [ ] AC4 Given a hook that adds two entries to `context`, then the Model reads them after the result and the transcript does not show them. Verify: a test at AS3 and one at AS2.
- [ ] AC5 Given a hook without `.catch` that means to refuse a command and throws first, then the command runs as without the mod. Given the same hook with a `.catch` that returns `{ deny }`, then it is refused. Verify: a test at AS5 for both.
- [ ] AC6 Given 16 calls at once, each waiting in one mod's hook for `next`, then all 16 run side by side and each gets its own answer. Verify: a test at the port with 16 steps that end only together.
- [ ] AC7 Given a hook that calls `next` twice, then the tool runs twice. Given one that waits for its calls on `$`, then it may wait 20 minutes. Verify: a test at AS5, and one that reads the value from the bounds.
- [ ] AC8 Given the reference build 2.1.358 with the mods of AC2 to AC4, then a fixture holds the tool result blocks and the context that its requests carry, and Ryuzi's requests equal it with the names replaced. Verify: a test at AS3 that compares the fixture, and the pull request names the recording steps.

## Test seam

AS3 of the root spec: recording Provider endpoints that answer with tool calls. AS5 for the mods, AS2 for the rows, and the port for AC6.

## Edge cases to pin

- A changed input that does not fit the tool's schema is refused as one from the Model is.
- A mod that is ended while a call waits in its hook: the call goes on as if the hook were skipped.
- A tool that is not offered raises no event.
- Escape during a call ends it although a mod still waits.

## Scope

Owns: mods/tool-call.
Touches shared: the loop that runs the tools of a Turn.
Out of scope: calls of sub-agents and of a workflow's agents (12).

## Hints (may be stale)

- `crates/ryuzi-engine/src/application/tools/turn_loop.rs` checks the offer, runs the PreToolUse commands, checks the permission, runs the tool and then the PostToolUse commands. The chain belongs between the first two steps and around the rest.

## Open questions

None.
