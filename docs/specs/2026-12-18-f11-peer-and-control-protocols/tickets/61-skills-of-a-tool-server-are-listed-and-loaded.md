---
id: f11-peer-and-control-protocols/61
type: story
title: "Skills that a tool server offers are listed and loaded"
status: ready-for-agent
blocked_by: []
covers: [R61]
areas: [mcp/skills]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 61: Skills that a tool server offers are listed and loaded

## Outcome

A connected tool server that offers skills has them in the Model's skill list and in the `/` menu, and the Skill tool loads one from the server. Demo path: connect a peer that offers one skill and let the Model call it.

## Why

2.1.353: "Skills from MCP servers are now generally available". 2.1.347 offered them on other clouds only after an administrator set `disableDirectMcpSkills` to `false`, and not in `claude -p`. The code of 2.1.337 holds the whole path behind the vendor's flag `tengu_wiggly_crystal` (chunk-pnr7bygn.js): a server of protocol revision 2026-07-28 declares the extension `io.modelcontextprotocol/skills`, the client lists with `skills/list` and its `cursor`, and loads one with `skills/get` and its `uri` (chunk-h64bbw9m.js).

Ryuzi has no vendor account whose plan or Provider decides, so it offers these skills for every Provider and in both modes. Managed `disableDirectMcpSkills` turns them off (29). Spec: f11-peer-and-control-protocols R61.

## Interfaces

Consumes (exists at this ticket's base):
- The client of a server without a handshake, revision 2026-07-28 (existing, ADR 0037, amendment of 2026-12-16).
- The Skill tool, the skill list that a request carries and the `/` menu (existing).
Produces:
- `the skills of the connected tool servers, each with its server, name, description and address` (29 turns them off)

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-skills-120x40.json for the shell and tests/fixtures/protocols/mcp-skills-print.json for print mode, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`. The cases are (a) a server with two skills: its requests, the skill list of the first request, and the rows of the `/` menu; (b) a call of the Skill tool for one of them, its question, its result and the requests to the server; (c) the same skill typed as a command; (d) a server of an older revision that declares the extension, one whose `skills/list` fails, one whose skill has the name of a project skill, and one that lists 300 skills; (e) `/mcp` with the details of the server and `View skills`. When the reference offers no skill with an API key, the cases run in the container of ADR 0078 with managed `disableDirectMcpSkills` `false`. A case that neither run shows is listed in the fixture's `coverage`, and the source of 2.1.337 decides it. Verify: manual: the fixtures exist, `make docs-check` accepts them, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a connected server that offers skills, then they are listed for the Model and in the `/` menu under the recorded names with the server's descriptions, with every Provider. Verify: a test at AS5 and a test at AS2 compare the fixtures, and one of them runs on the OpenAI wire.
- [ ] AC3 Given a call of the Skill tool for one, then the user is asked as (b) records, the skill is fetched from its server, and its text reaches the Model as recorded. Given the command, then it does what (c) records. Verify: a test at AS5 and a test at AS2 compare the fixtures.
- [ ] AC4 Given the servers of (d), then no `skills/list` goes to a server of an older revision, a failed listing leaves the server's tools as they are, and the name clash and the limit are as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given a skill of a server whose text names allowed tools, then it allows no tool by itself, because a server's text never grants permission (ADR 0037, the anti-goal of the spec), whatever the recording shows. Verify: a test at AS5 calls a tool that only the skill allows.
- [ ] AC6 Given `/mcp`, then the details of the server offer `View skills` as (e) records. Verify: a test at AS2 compares the fixture.
- [ ] AC7 The ledger row of R61 in `ledger.md` has the state `delivered` with the new tests as proof, and its gap names only the cases that no run could show. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec with a test-local peer of revision 2026-07-28 that offers skills, and AS2 for the menu and the panel.

## Scope

Owns: mcp/skills.
Touches shared: the skill list and the Skill tool (one more source), and the `/mcp` details (one row).
Out of scope: the managed setting itself (29, which waits for the managed source of f09), a server's prompts as commands (F03), and the skills of the vendor's connectors (R34).

## Open questions

None.
