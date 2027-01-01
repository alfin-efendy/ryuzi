---
id: f12-background-and-delegated-work/115
type: story
title: "The reply box answers a question and keeps its Session"
status: ready-for-agent
blocked_by: []
covers: [R41, R42]
areas: [agent-view/reply]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 115: The reply box answers a question and keeps its Session

## Outcome

A reply that is typed in the agent view goes to the Session it was typed for, whatever the list does meanwhile, and a Session's question can be read and answered there in full. Demo path: open the box on a Session that asks a question with three choices and press `2`.

## Why

Spec: f12-background-and-delegated-work R41, R42. The changelog names three faults of the view to check, and the source has parts of the box that Ryuzi lacks.

- 2.1.354: "Fixed the reply box in `claude agents` closing when the list re-sorted, which sent the rest of the reply to a new or different session". Ryuzi's box belongs to the selected row (`replying` in `apps/cli/src/adapters/input/tui/agent_view/reply.rs`). When that row goes, or moves into a collapsed section, the row in its place is selected, and the next keys go there.
- 2.1.353: "Fixed `claude agents` cutting long questions to one line, and a background session's second question disappearing after the first was answered".
- 2.1.352: "Fixed sessions still showing as needing input after you answered Claude's question while a background agent was running".
- In the box the source offers the suggested reply of a Session that waits, number keys for the choices of a question, and a cursor that moves (chunk-d49htyb6.js). The recording has `/rename` in a reply, which renames the Session in the list too and runs while a Turn does (`tests/fixtures/background/agent-view-leaving-120x40.json`).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a Session asks a question of 300 characters with three choices, then a second one, when a reply is typed while another Session ends and the list sorts again, when a Session waits with a suggested reply, and when a question is answered while a background sub-agent runs, then the screens, the jobs and the requests are recorded. Verify: the new fixture tests/fixtures/background/agent-view-reply-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given an open box with typed text, when the list sorts again, when the Session's row moves into a collapsed section, and when the Session is removed by another Client, then no key goes to another Session or starts one. In the first two cases the box stays with its text, and in the third it closes and says why as recorded. Verify: a test per case reads the requests of every Session.
- [ ] AC3 Given a question that is longer than a row, then the box shows all of it, wrapped, and its choices. Given a second question after the first was answered, then it stands in the box. Verify: tests compare the fixture.
- [ ] AC4 Given a question with choices, then a number key answers with that choice and the Session goes on. Given a permission question, then the box sends nothing and says to open the Session, as today. Verify: a test reads the Session's next request.
- [ ] AC5 Given a Session with a suggested reply, then the box offers it as recorded, and the recorded key takes it. Left, Right, Home and End move the cursor in the box. Verify: tests compare the fixture.
- [ ] AC6 Given `/rename <name>` as a reply, then the Session has the name in the list and in its shell, also while its Turn runs. Verify: a test compares commands-idle and commands-busy of the recording.
- [ ] AC7 Given an answered question while a background sub-agent of that Session runs, then the Session stands under Working and `agents --json` gives no `waitingFor`. Verify: a test reads both after the answer.
- [ ] AC8 The ledger row of R42 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out. The Sessions are observed at AS4.

## Edge cases to pin

- A reply of several pasted lines.
- Two Clients with the view open: the last answer to a question is refused as in the Session.
- A Session that is given up while its box is open.

## Scope

Owns: agent-view/reply.
Touches shared: `apps/cli/src/adapters/input/tui/agent_view/reply.rs` and the assessment of a job (R55).
Out of scope: the view's own commands (112); answering a permission question from the view, which the Session keeps (no observer, no approval).

## Open questions

None.
