---
id: f12-background-and-delegated-work/76
type: story
title: "Apply a definition's permission mode and skills to a sub-agent"
status: ready-for-agent
blocked_by: [05]
covers: [R14]
areas: [agent-definition-members]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 76: Apply a definition's permission mode and skills to a sub-agent

## Outcome

An agent definition that sets `permissionMode` or `skills` runs as written. Demo path: `ryuzi -p "Do the work." --agents agents.json` with a type that has `permissionMode` `acceptEdits` and Write among its tools, and see the file it wrote.

## Why

Ryuzi refuses to start a type whose `permissionMode` differs from the Session's, and drops `skills` without a word. The reference applies both, as recorded. Spec: f12-background-and-delegated-work R14.

## Interfaces

Consumes (exists at this ticket's base):
- Agent definitions from `--agents` and their members (from 05).
Produces (exact, because later tickets and the ledger build on it):
- `a definition's permissionMode and skills apply to its sub-agent`

## Acceptance criteria

- [ ] AC1 A sub-agent of a type with `permissionMode` `acceptEdits` writes in the Workspace without a question, and one without the member is refused, as cases `m2-permissionMode` and `m2-write-base` record. Verify: tests in `apps/cli/tests/tool_loop/agent_options.rs` that replay both cases.
- [ ] AC2 The source's rule for a Session mode and a definition's mode together is built: which one wins, and what a Session in plan mode or with bypass does. A definition never lets a sub-agent do what a deny rule of the Session forbids. Verify: unit tests, one per pair of modes the source tells apart, and the report names the lines read.
- [ ] AC3 A type with `skills` gets each named skill's tags and body after its prompt in its first message, as case `m2-skills` records. A name that is no skill is treated as the source treats it. Verify: a test in `agent_options.rs` that replays the case.
- [ ] AC4 A type that sets `hooks` is still refused in the present words, after the two members above stop being refused or dropped. Verify: a test that starts a type with all three members.
- [ ] AC5 The ledger row of R14 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The print Client against the offline Provider in `apps/cli/tests/tool_loop/`, and the engine's unit seam for the modes.

The recording exists; do not record again. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here. The fixture is `tests/fixtures/background/agent-options-print.json`.

## Scope

Owns: agent-definition-members.
Touches shared: the Agent launch code and the skill expansion.
Out of scope: `mcpServers` (77); `hooks` (f10-extensions-and-hooks/15); the same members in agent files, which ADR 0066 keeps without effect (F10).

## Hints (may be stale)

- The function to change most is `unsupported` in `crates/ryuzi-engine/src/application/tools/agent.rs`, and the launch that follows it.
- The skill's part of the recorded message has the tags `command-message`, `command-name` and `skill-format`, then `Base directory for this skill:` and the body.

## Open questions

None.
