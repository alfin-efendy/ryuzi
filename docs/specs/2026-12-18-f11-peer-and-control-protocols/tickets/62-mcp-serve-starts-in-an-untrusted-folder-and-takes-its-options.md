---
id: f11-peer-and-control-protocols/62
type: story
title: "mcp serve starts in a folder that is not trusted and takes its options"
status: ready-for-agent
blocked_by: []
covers: [R36]
areas: [mcp/serve-start]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 62: mcp serve starts in a folder that is not trusted and takes its options

## Outcome

`ryuzi mcp serve` answers a client also in a folder that nobody trusted, says on stderr which hooks it leaves out, and takes `-d`, `--debug` and `--verbose`. Demo path: pipe an `initialize` to `ryuzi mcp serve` in a fresh folder and read the answer.

## Why

Ryuzi refuses such a folder with `ryuzi: unsupported invocation` (`run` in the module `serve` of `apps/cli/src/adapters/input/cli/mcp.rs`), and it takes no option. The reference serves it and prints (chunk-3ex2y680.js) ``Claude Code won't run the hooks in the settings of <folder>, because that folder is not trusted. If you trust it, run `claude` there, accept the trust prompt, then start this server again.`` With `--restricted` it does not start and says so. No fixture records any of this (`tests/fixtures/protocols/mcp-serve-stdio.json` ran in a trusted folder). Spec: f11-peer-and-control-protocols R36.

## Interfaces

Consumes (exists at this ticket's base):
- The stdio MCP server of `ryuzi mcp serve` with its tool list and its Read (existing).
- What print mode withholds in a folder that is not trusted: its hooks, allow rules and added directories (existing, ADR 0005, ADR 0052).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-serve-start.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`. Each case pipes an `initialize`, a `"tools/list"` and a `"tools/call"` of Read. The cases are (a) a folder that is not trusted, with no settings, with a hook in its project settings, and with an allow rule there; (b) `-d`, `--debug` and `--verbose` in a trusted folder; (c) `--restricted`, and an option that does not exist. Each case holds stdout, stderr, the exit status and the files left. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a folder that is not trusted, then the server answers as case (a) records. When the folder's own settings declare hooks, then stderr holds the recorded notice with Ryuzi's names (ADR 0003), and no command of the folder runs. Verify: a test at AS5 compares the fixture, and its hook would leave a file.
- [ ] AC3 Given an allow rule in the settings of a folder that is not trusted, then it allows no tool call of a client (ADR 0005). Verify: a test at AS5 with a rule for a file outside the folder.
- [ ] AC4 Given the options of (b), then stdout holds only protocol lines and the other output is as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given `--restricted` and an unknown option, then stderr and the exit status are as case (c) records, with Ryuzi's names, and no line reaches stdout. Verify: a test at AS1 compares the fixture.
- [ ] AC6 The ledger row of R36 in `ledger.md` names the new tests as proof, and its gap loses the folder and the options. When nothing is left of the gap, the state is `delivered`. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a second client drives `ryuzi mcp serve` over stdio, as `mcp_serve_stdio` does, which stays a guard.

## Scope

Owns: mcp/serve-start.
Touches shared: none.
Out of scope: running the listed tools (46, 47), and serving over HTTP (R37, withdrawn).

## Open questions

None.
