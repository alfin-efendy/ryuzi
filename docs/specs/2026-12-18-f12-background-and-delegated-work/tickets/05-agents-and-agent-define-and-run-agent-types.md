---
id: f12-background-and-delegated-work/05
type: story
title: "--agents and --agent define and run agent types"
status: ready-for-agent
blocked_by: [03]
covers: [R14, R15]
areas: [agent-options]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: --agents and --agent define and run agent types

## Outcome

`--agents` adds agent types to the Session from JSON, or in print mode from a file, and `--agent` or the `agent` setting runs the main conversation as one named agent. Demo path: run print mode with `--agents '{"reviewer":{"description":"Reviews code","prompt":"You review code."}}' --agent reviewer` on the mock Provider and read the main request.

## Why

The open work of R14 and R15. Spec: f12-background-and-delegated-work R14, R15.

## Interfaces

Consumes (exists at this ticket's base):
- The agent type list, the file agents of ADR 0066 and their tool narrowing (existing).
- The root help rows of `--agents` and `--agent` (existing; the parser does not read them yet).
- `the built-in type registry and fork inheritance` (from 03)
Produces (exact, because later tickets and the ledger build on it):
- `--agents` definitions with a `model` or an `effort` member keep both members
- `Session agent definitions with prompt and narrowed tools`
- `ledger rows R14, R15 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given print mode with `--agents` and a JSON object that holds one definition with `description`, `prompt`, `tools` and `disallowedTools`, then the environment text lists the type with its description and tools, and an Agent call with that `subagent_type` starts a sub-agent whose request carries the definition's `prompt` as its instruction and offers only the tools that `tools` and `disallowedTools` leave. Today the option is not read. Verify: an AS3 test with the mock Provider that compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 Given print mode with `--agents` and the path of a file that holds the same JSON, then the result equals AC1's. Given a path that cannot be read, or JSON that cannot be parsed, then stdout, stderr and the exit status equal the recording, with Ryuzi's name where the recording names the product (ADR 0003). Verify: an AS3 test with the mock Provider and the command line, against the same recording.
- [ ] AC3 Given a definition with a `model` and an `effort` member, then the parsed definition holds both unchanged, and the effect on the sub-agent's request is checked by 04. Verify: a unit test of the parser of `--agents`.
- [ ] AC4 Measure `--agents` with and without each of `isolation`, `background`, `permissionMode`, `skills`, `hooks`, `mcpServers` and `color`. ADR 0066 ignores these for files only. Match the recorded CLI behaviour, including any honoured member. Stop and report before landing if implementing it would exceed M or require another family’s work. Never accept a deviation in R14 without an ADR. Verify: AS3 compare validation, child requests, permissions, launch and effects per member. Use inert local definitions, flag command execution for the outside-sandbox harness and check R14 with `make docs-check`.
- [ ] AC5 Given `--agent reviewer` and a definition named `reviewer`, then the main conversation's first request carries the definition's `prompt` as its instruction, in the form that the new recording shows, and offers only the tools that the definition's `tools` and `disallowedTools` leave. The prompt text is the definition's own and compared whole. The text that Ryuzi's own instructions add around it is Ryuzi's wording (ADR 0025, ADR 0079), compared by the selected role, assigned task and allowed tools. Today the option is not read. Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds.
- [ ] AC6 Given `"agent": "reviewer"` in the user's settings file or the project's `.ryuzi/settings.json` (ADR 0005), then the main request equals AC5's, and `--agent` with another name overrides the setting. An unknown agent name ends as the recording shows. Verify: an AS3 test with the mock Provider against the same recording, with the reference's `.claude/settings.json` and `agent` setting replaced by Ryuzi's files in the test.
- [ ] AC7 Given the shell started with `--agents` and `--agent`, then its first request carries the same type list, instruction and tools as AC1 and AC5. Verify: an AS2 test on conhost (ADR 0001) that reads the shell's first request, against a new recording of an interactive launch that this ticket adds.
- [ ] AC8 Record a `--agents` definition with a Model selected by `--agent` and check the main request uses the recorded Model. Keep any missing F10 contributions in a partial gap. The ledger rows of R14 and R15 name their new proof and carry the state that the root spec's rules give. Verify: replay the main Model choice at AS3 and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

The family spec's Testing decisions: an AS3 test with the mock Provider and the command line, which compares the requests, the tool results, the stream records, the output and the exit status, and an AS2 test on conhost for the shell.

## Edge cases to pin

- A `--agents` definition that has the name of a file agent or of a built-in type: the recording shows which one the reference lists and runs.
- `--agent` names an agent whose `tools` leave no tool: the zero-tools refusal that ADR 0066 lists, if the recording shows the same.

## Scope

Owns: agent-options, and the state and proof of the ledger rows of R14 and R15.
Touches shared: the Agent tool's code in the engine and the option parser, after 03. 02, 03, 05 and 26 change Agent launch preparation in `application/tools/agent.rs`. Land one change at a time and rebase after each landing.
Out of scope: agent files and plugin agents (F10). The `model` and `effort` members of an agent file stay ignored, as ADR 0066 decides, so a Model for `--agent` applies to a `--agents` definition only. The effect of `model` and `effort` on a sub-agent (04).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The reference's definition members: `chunk-ct0ywn12.js` (the schema with `description`, `tools`, `disallowedTools`, `prompt`, `model`, `skills`, `maxTurns` and the others).
- The option rows are in `apps/cli/src/adapters/input/cli/help.rs`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
