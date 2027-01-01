---
id: f07-context-and-memory/48
type: story
title: "/cd switches the project's hooks, skills, commands and tool servers"
status: ready-for-agent
blocked_by: [43]
covers: [R50]
areas: [context/change-extensions]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: /cd switches the project's hooks, skills, commands and tool servers

## Outcome

After `/cd <path>` the hooks, skills, commands, agents and tool servers of the new folder are there, and those of the old project are gone. Demo path: move from a project with the command `/alpha` to one with `/beta`, type `/`, and see `/beta` alone.

## Why

Ticket 43 loads the new folder's settings and rules. What a project contributes beside them still comes from the old folder. Spec: f07-context-and-memory R50.

Static reading of the reference, which the recording confirms or corrects (chunk-wzsfm6gq.js): the move collects the project's tool servers of the new folder that nobody has approved and asks about them. When the choice cannot be saved it prints `Moved to <folder>. One or more MCP server choices couldn't be saved (check permissions on .claude/settings.local.json), so you'll be asked again next time.` In a launch in bypass mode it prints `MCP servers here that aren't approved yet stayed off · run claude here without bypass permissions to approve them`.

## Interfaces

Consumes (exists at this ticket's base):
- `one reload of the project's settings when the Session's folder changes` (from 43)
- The loaders of project hooks, skills, commands and agents, and the approval dialog for a project's tool servers (existing, F10 and F11).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358, the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` and two trusted folders A and B that each have a hook, a skill, a command, an agent file and a tool server in `.mcp.json`, when the cases below run, then they are recorded as tests/fixtures/context/cd-extensions-120x40.json. The cases are (a) `/cd` from A to B with B's server approved before, then the slash menu, a prompt and a call of B's server; (b) B's server not approved, answered with each choice; (c) the same with a local settings file of B that is read-only; (d) a launch in bypass mode; (e) `/cd` back to A. Each case names the rows, the tools of the next request, the processes that run and the hooks that ran. The hooks run outside the sandbox. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given case (a), when Ryuzi runs it, then the slash menu, the skills and agents of the next request, and the hook that runs for the next call are B's and the user's, and none is A's. Verify: a test at the shell seam compares the menu, the request and a mark that each hook writes.
- [ ] AC3 Given case (a), then A's tool server is stopped, B's is started, and the next request offers B's tools as recorded. Verify: a test at the shell seam with two stub servers.
- [ ] AC4 Given the cases (b), (c) and (d), then the dialog, the lines after the move and the saved choice equal the recording, with Ryuzi's names (ADR 0003, ADR 0005). A server that nobody approved is never started. Verify: a test at the shell seam compares the rows and counts the starts.
- [ ] AC5 Given case (e), then A's contributions are back, without a second question about a server that was approved. Verify: the same test.
- [ ] AC6 Given the new tests, when the ledger is updated, then the row of R50 in `ledger.md` has the state `delivered` with them as proof and no gap. Verify: `make docs-index` and `make docs-check` pass.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40, with stub tool servers and hooks that write marks, against the mock Provider.

## Edge cases to pin

- A background command or a sub-agent that was started in A goes on with what it was started with.
- The hook events of the move and the project variable that a hook gets are F10's (f10/R9).

## Scope

Owns: context/change-extensions.
Touches shared: the loaders of F10 and the tool servers of F11.
Out of scope: the rules and the instructions (43), plugins, which belong to the user's settings, and `set_cwd` (f11-peer-and-control-protocols/40).

## Open questions

None.
