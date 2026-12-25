---
id: f12-background-and-delegated-work/90
type: story
title: "Choose and open a Session in the agent view"
status: ready-for-agent
blocked_by: [67, 68]
covers: [R42]
areas: [agent-view-navigation]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 90: Choose and open a Session in the agent view

## Outcome

`ryuzi agents` lets a person move through the listed Sessions and open one. Demo path: start two Sessions with `--bg`, run `ryuzi agents`, press Down to the second one, press Enter, and type a prompt in it.

## Why

The view lists Sessions and moves no selection. Enter opens nothing but the Session the view was left from, so a listed Session can only be reached with `attach` and its id. Spec: f12-background-and-delegated-work R42.

## Interfaces

Consumes (exists at this ticket's base):
- The view, its sections and its dispatch (from 67).
- The options of the view and of its Sessions (from 68).
- Attaching a Client to a Session, and waking a stopped one (exist already).
Produces (exact, because later tickets and the ledger build on it):
- `the agent view opens the selected Session and takes its Client back`

## Acceptance criteria

- [ ] AC1 What the present recordings leave out is recorded: Up and Down over headings and rows of three sections, Enter on a heading, Enter on a working, a waiting and a stopped Session, and the selection after the opened Session ends or is stopped. Verify: a new recording `agent-view-open-120x40.json` in `tests/fixtures/background/`.
- [ ] AC2 Up and Down move the selection as recorded, and the selected Session stays selected when the list changes. Verify: a unit test beside `agent_view.rs`.
- [ ] AC3 Enter with an empty composer opens the selected Session at the size of the view, as the screens `session` and `back-view` of `agent-view-options-120x40.json` record it. A stopped one is woken first. Verify: an AS2 test in `apps/cli/tests/terminal_agents.rs`.
- [ ] AC4 When the opened Session is left or ends, the view comes back with that Session selected, and `enter to return` stands in its footer where recorded. The terminal modes are those of the view again. Verify: the same AS2 test, with a second opening.
- [ ] AC5 With a draft in the composer Enter still dispatches it. Verify: a unit test.
- [ ] AC6 The ledger row of R42 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The view's unit seam, and conhost tests with a service of the test's own profile (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: agent-view-navigation.
Touches shared: the attach Client.
Out of scope: leaving a Session with ←, reply and removal (91); rename, pin, group, find and the shortcuts panel (F02); interactive Sessions of other terminals, unless AC1 shows that they open.

## Hints (may be stale)

- The functions to change most are `run` and `selection` in `apps/cli/src/adapters/input/tui/agent_view.rs`.
- The recorded footer of a selected row is `enter to open · space to reply · ctrl+x to remove · ? for shortcuts`.

## Open questions

None.
