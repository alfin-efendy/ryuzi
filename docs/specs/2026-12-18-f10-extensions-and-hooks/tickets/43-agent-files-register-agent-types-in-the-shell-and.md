---
id: f10-extensions-and-hooks/43
type: story
title: "Agent files register agent types in the shell and from plugins"
status: ready-for-agent
blocked_by: []
covers: [R73]
areas: [agents/contribution]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: Agent files register agent types in the shell and from plugins

## Outcome

A plugin's agent files register as `<plugin>:<agent>` types, the shell offers agent types, and the front matter keys are read and checked as the reference reads them. Demo path: put an agent file in a plugin and read the agent types a turn offers.

## Why

A plugin's agents are not offered, and the shell offers no agent type. Spec: f10-extensions-and-hooks R73.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a plugin with an agent file, then its type is `<plugin>:<agent>`, and `apps/cli/tests/tool_loop/agent.rs::plugin_agents_are_no_types` is replaced. Verify: a test at AS5.
- [ ] AC2 Given the shell, then it offers the agent types as recorded. Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given each front matter key and each error case of an agent file, then it is read and reported as recorded. Verify: a test at AS1.
- [ ] AC4 The ledger row of R73 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1, AS2 and AS5 of the root spec.

## Scope

Owns: agents/contribution.
Touches shared: none.
Out of scope: What an agent type does once the Agent tool runs it, and `/agents` (F12).

## Open questions

None.
