---
id: f12-background-and-delegated-work/03
type: story
title: "The built-in agent types and the fork type are offered"
status: ready-for-agent
blocked_by: [01]
covers: [R10, R11]
areas: [agent-types]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The built-in agent types and the fork type are offered

## Outcome

Print mode and the shell list the built-in agent types `Explore`, `general-purpose`, `Plan` and `statusline-setup`, and an Agent call can start each of them. Two variables remove types. A call with `subagent_type` `fork` starts a sub-agent that inherits the conversation. Demo path: read the agent types in the environment text of a print-mode request, then script an Agent call with `subagent_type` `fork` and read the sub-agent's request.

## Why

The open work of R10 and R11. Spec: f12-background-and-delegated-work R10, R11.

## Interfaces

Consumes (exists at this ticket's base):
- The list of agent types in the environment text, with `general-purpose` and the file agents of ADR 0066 (existing).
- `ledger rows R1 of the family are delivered` (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `RYUZI_DISABLE_EXPLORE_PLAN_AGENTS`, `RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS` and `RYUZI_FORK_SUBAGENT` are read from the environment (the reference's `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS`, `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` and `CLAUDE_CODE_FORK_SUBAGENT`, renamed by ADR 0004)
- `the built-in type registry and fork inheritance`

## Acceptance criteria

- [ ] AC1 Given a print-mode run on the mock Provider with no agent files, then the environment text of the main request lists the agent types `Explore`, `general-purpose`, `Plan` and `statusline-setup`, in this order (names sorted ignoring case, as ADR 0066 lists them). The recorded list also holds the name `claude`, which this ticket does not build, and the test leaves it out of the comparison. Today only `general-purpose` is listed. Verify: an AS3 test with the mock Provider that compares the list with the list at `expected.requests[0].messages[1].blocks[0].agentTypes` of `tests/fixtures/background/subagent-offer-print.json` (request 1).
- [ ] AC2 Given a scripted Agent call for each of `Explore`, `Plan` and `statusline-setup`, then the sub-agent's request offers the tools and carries the instruction facts that a new recording of the reference shows for that type, and the call's launch result is the same as for `general-purpose`. The instruction text is Ryuzi's own wording (ADR 0025, ADR 0079), so the test compares the facts it carries, including each role, task boundaries, allowed operations and reporting instructions. Verify: an AS3 test with the mock Provider against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 Given `RYUZI_DISABLE_EXPLORE_PLAN_AGENTS` set, then the environment text lists no `Explore` and no `Plan`, and an Agent call with either type is refused as an unknown type, with the refusal that ADR 0066 lists. Verify: an AS3 test with the mock Provider against a new recording of the reference taken with `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS` set (ADR 0004: the recording sets the reference's name, Ryuzi's test sets Ryuzi's).
- [ ] AC4 Given `RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS` set, then a print-mode run lists no built-in type, `general-purpose` included, and answers an Agent call as the new recording shows, while the shell, which is interactive, still lists all four types. Verify: an AS3 test with the mock Provider against a new recording taken with `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` set, and an AS2 test on conhost (ADR 0001) that compares the shell's request.
- [ ] AC5 Given `RYUZI_FORK_SUBAGENT` set and a scripted Agent call with `subagent_type` `fork`, then the sub-agent's first request carries the parent's conversation so far, runs on the parent's Model and effort even when the call carries `model` or `effort`, and gets the tool offer that the new recording shows. Given the variable unset, the call is answered as the recording shows for that case. The recording also shows whether the Agent description names `fork` with the variable unset, and Ryuzi's description follows it: the `fork` marker of `subagent-offer-print.json` is checked here. Verify: an AS3 test with the mock Provider against a new recording of the reference taken with `CLAUDE_CODE_FORK_SUBAGENT` unset and set.
- [ ] AC6 The ledger rows of R10 and R11 name their new proof and carry the state that the root spec's rules give. The row of R10 stays `partial` and names `claude` and `claude-code-guide` in its gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, and an AS2 test on conhost for the shell.

Guard, true before this ticket: an unknown `subagent_type` is refused and the refusal lists the types (`unknown_type` tests).

## Edge cases to pin

- A file agent named like a built-in type replaces it, as ADR 0066 does for `general-purpose`.
- A fork call with `isolation` `remote` is refused as the recording shows (the reference refuses it because a remote Session cannot inherit the conversation).

## Scope

Owns: agent-types, and the state and proof of the ledger rows of R10 and R11.
Touches shared: the Agent tool's code in the engine, after 01. 02, 03, 05 and 26 change Agent launch preparation in `application/tools/agent.rs`. Land one change at a time and rebase after each landing.
Out of scope: `workflow-subagent` (44), reading agent files (F10), the type named `claude` and the type `claude-code-guide`. The recorded print environment lists `claude`, no spec row owns it, and the recorded shell environment adds `claude-code-guide`, whose instructions are about the reference's own product, documentation and hosted services. Both wait until the family spec says what Ryuzi offers under those names. `/fork` is F06's.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/subagent-offer-print.json` (print list), `tests/fixtures/background/subagent-background-120x40.json` (`launches[0].requests[1].messages[1].blocks[0].agentTypes` for the shell list); a new recording for the types, the variables and `fork`.
- The built-in types of the reference: `chunk-apeq4vjx.js` (`agentType:"Explore"`, `"Plan"`, `"statusline-setup"`, the fork definition with `model:"inherit"`).
- The built-in `general-purpose` type and the list text are in `crates/ryuzi-engine/src/application/tools/agent.rs`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
