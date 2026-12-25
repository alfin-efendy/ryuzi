---
id: f12-background-and-delegated-work/78
type: story
title: "Offer the fork type and worktree isolation in the shell"
status: ready-for-agent
blocked_by: [07, 26]
covers: [R11, R12, R61]
areas: [agent-shell-offer]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 78: Offer the fork type and worktree isolation in the shell

## Outcome

In the interactive shell the Model can start a fork and run a sub-agent in a worktree of its own, as in print mode. Demo path: in a git repository ask the shell for a sub-agent with isolation `worktree`, and see its folder under `.ryuzi/worktrees` while it runs.

## Why

The shell never offers the fork type. In a repository it refuses isolation and says that the build cannot make a worktree yet, although print mode makes one. Its refusal of a Model that needs consent speaks of a non-interactive run. Spec: f12-background-and-delegated-work R11, R12 and R61.

## Interfaces

Consumes (exists at this ticket's base):
- The Agent tool in the shell (from 07).
- A sub-agent in a temporary worktree in print mode (from 26).
- The fork type in print mode, and `/subtask` in the shell (exist already).
Produces (exact, because later tickets and the ledger build on it):
- `the shell offers fork and worktree isolation`

## Acceptance criteria

- [ ] AC1 The interactive reference is recorded in a git repository: the Agent tool's description and schema with `CLAUDE_CODE_FORK_SUBAGENT` unset, true and false, a fork the Model starts, and a sub-agent with isolation `worktree` that changes nothing and one that changes a file, with their rows and notices. Verify: a new recording `agent-shell-offer-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 The shell offers `fork` and launches it on the rule AC1 recorded, with the conversation's request as `/subtask` has it. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/subagent_recordings.rs`.
- [ ] AC3 In the shell a sub-agent with isolation `worktree` works in its own worktree, which is removed when it changed nothing, and kept and named when it changed something. The shell takes keys while the worktree is made. Verify: an AS2 test on conhost (ADR 0001) in `apps/cli/tests/terminal_agent_commands.rs`.
- [ ] AC4 A sub-agent whose Model needs consent is refused in the shell in words that do not speak of a non-interactive run. Print mode keeps its words. Verify: a test in each Client.
- [ ] AC5 The ledger rows of R11, R12 and R61 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The shell's unit seam of `subagent_recordings.rs`, and conhost tests in a temporary git repository.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-shell-offer.
Touches shared: the Agent launch code and the shell's background agents code.
Out of scope: the background switches (79); teammates with the fork type on, beyond what AC1 shows; isolation `remote`, which waits for the server phase.

## Hints (may be stale)

- The functions to change most are `enable_agents_with`, which forces the fork off in the shell, and `isolation`, both in `crates/ryuzi-engine/src/application/tools/agent.rs`.
- The consent words come from `apps/cli/src/adapters/input/selection.rs`.
- ADR 0091 says how the shell starts sub-agents.

## Open questions

None.
