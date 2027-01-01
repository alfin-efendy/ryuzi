---
id: f02-terminal-interaction/168
type: story
title: "Refused calls join their group, and agents of one reply are one tree"
status: ready-for-agent
blocked_by: []
covers: [R79]
areas: [screen/group-folding]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 168: Refused calls join their group, and agents of one reply are one tree

## Outcome

A group row counts the calls that did not run, several sub-agents of one reply stand in one tree, and a reopened Session shows what a Stop hook said. Demo path: deny two of four reads and read one row: `Read 2 files, did not run 2 other calls · 1 failed`.

## Why

Three recorded differences stand in the ledger of R79: `tests/fixtures/terminal/reopened-call-kinds-120x100.json` has the folded row, `tests/fixtures/terminal/reopened-agents-and-writes-120x100.json` has `● 2 agents finished` over the agents, and `tests/fixtures/terminal/reopened-other-rows-120x100.json` shows a Stop hook's words, a prompt that a hook refused and the answer of `/model` after a resume. Ryuzi keeps the rows of each refused call, draws each agent alone and loses the three rows. A fourth is in the ledger of f12-background-and-delegated-work R36: two calls to one tool server in a row are one row, `Called peer 2 times` (`tests/fixtures/background/bg-mcp-task-tty-120x40.json`), and Ryuzi draws `Called peer` twice. The changelog of 2.1.353 also fixed "a blank row under full-width tool summaries". Spec: f02-terminal-interaction R79.

## Interfaces

Consumes (exists at this ticket's base):
- The groups of `grouped.rs`, the agents' rows and the Session journal (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the cases of `tests/fixtures/terminal/reopened-call-kinds-120x100.json` with denied and rejected calls, then the group row equals the recording, live and reopened, and a click opens the rows of each call. Given two calls to one tool server in a row, then one row counts them as `tests/fixtures/background/bg-mcp-task-tty-120x40.json` shows it. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when one reply starts two, three and five sub-agents that run, end, fail and are refused, when a group's summary is exactly as wide as the screen and one cell wider, and when a call is refused inside a running group, then the rows at each stage are recorded, with Ctrl+O and a click. Verify: the new fixture tests/fixtures/terminal/agent-trees-and-full-rows-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given the agents of one reply, then they stand in one tree with the recorded first row and states. An agent that a later reply starts stands alone. Verify: a test at the terminal seam compares the fixture and the case `agents` of `tests/fixtures/terminal/reopened-agents-and-writes-120x100.json`.
- [ ] AC4 Given a summary as wide as the screen, then no blank row follows it, in fullscreen and classic. Verify: the same test.
- [ ] AC5 Given a Session whose Stop hook spoke, whose prompt a hook refused and whose Model was changed, when it is reopened, then these rows stand as `tests/fixtures/terminal/reopened-other-rows-120x100.json` records them, and the next request holds nothing of them that it did not hold before. Verify: a test reopens the Session and reads the mock's log.
- [ ] AC6 The ledger row of R79 cites the fixture and tests and loses these parts of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/group-folding.
Touches shared: the Session journal (three kinds of entry).
Out of scope: the focus view (167) and the screen-reader's reading of several agents, which keeps its form unless AC2 shows another.

## Open questions

None.
