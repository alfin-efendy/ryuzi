---
id: f12-background-and-delegated-work/114
type: story
title: "The agent view finds, names, pins and groups Sessions"
status: ready-for-agent
blocked_by: []
covers: [R84]
areas: [agent-view/organizing]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 114: The agent view finds, names, pins and groups Sessions

## Outcome

In a long list a person finds a Session by typing, gives it a name, pins it, sorts the list into groups and reads all keys with `?`. Demo path: run `ryuzi agents`, press Ctrl+F after typing a word and see only the matching rows.

## Why

The view's keys are named in the recorded footer (`? for shortcuts`, `tests/fixtures/background/agent-view-actions-120x40.json`), and Ryuzi answers none of them. The source binds Ctrl+F to find, Ctrl+T to pin, Ctrl+R to rename, Ctrl+S to change the grouping and Ctrl+Up and Ctrl+Down to jump between headings (chunk-z0vtgbmd.js, context Agents). The recording also keeps a collapsed section for the next launch and names in the title how many Sessions wait. Spec: f12-background-and-delegated-work R84.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with six Sessions in two folders, when each of these keys and `?` is pressed, with a match and without one, on a row and on a heading, and when the view is left and opened again, then the screens, the footers and the title are recorded. Verify: the new fixture tests/fixtures/background/agent-view-organizing-120x40.json exists and names 2.1.358.
- [ ] AC2 Given `?` on an empty composer, then the shortcuts panel opens with the recorded rows, less those whose action Ryuzi does not have, and a key closes it. Verify: a test compares the fixture, and a second one presses every key that the panel names.
- [ ] AC3 Given a word and Ctrl+F, then the list keeps the Sessions that match as recorded, arrows and Enter work on them, and Escape brings the whole list back. Verify: a test compares the fixture.
- [ ] AC4 Given Ctrl+R on a Session, then its new name shows in the view, in `agents --json` and on its composer's rule, and `attach <name>` finds it. An empty name changes nothing. Verify: a test reads the three places.
- [ ] AC5 Given Ctrl+T, then the Session stands in the pinned section and stays there for the next launch. Given Ctrl+S, then the list is grouped as recorded, and the jump keys go from heading to heading. Verify: tests compare the fixture.
- [ ] AC6 Given a section that was collapsed, then the next launch has it collapsed, and its rows are counted in the heading. Given Sessions that wait, then the terminal title counts them. Verify: tests compare the fixture.
- [ ] AC7 The ledger row of R84 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- A Session that ends while the list is filtered.
- A name with control characters is cleaned as a typed one is.
- A rebound key: the panel names the key in force.

## Scope

Owns: agent-view/organizing.
Touches shared: the keybinding context Agents (the actions are items of f02-terminal-interaction R57).
Out of scope: the reply box (115); naming a Session from its own shell (f06-sessions-and-history/09); groups that the recording shows only with the vendor's cloud Sessions.

## Open questions

None.
