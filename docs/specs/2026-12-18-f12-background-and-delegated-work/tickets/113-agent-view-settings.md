---
id: f12-background-and-delegated-work/113
type: story
title: "Two settings say how the agent view opens"
status: ready-for-agent
blocked_by: []
covers: [R83]
areas: [agent-view/settings]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 113: Two settings say how the agent view opens

## Outcome

A person can start Ryuzi in the agent view, and can keep the Left key from opening it. Demo path: set `defaultToAgentsView` in `/config`, run `ryuzi` and see the agent view.

## Why

The reference keeps two user keys that Ryuzi does not read: `defaultToAgentsView`, off by default, with which the program starts in the view, and `leftArrowOpensAgents`, on by default, with which Left on an empty composer opens it (chunk-48dbct1s.js). `/config` shows them as `Open agents view by default` and `← opens agents` (chunk-ysk8xgv5.js), and the footer hint `← for agents` follows the second. Spec: f12-background-and-delegated-work R83.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when it starts with `defaultToAgentsView` true in the profile, alone, with a prompt, with `--resume`, in print mode and with the agent view switched off, when `leftArrowOpensAgents` is false, and when the footer stands idle, then the first screens, the footer over its first ten seconds and the two `/config` rows are recorded. Verify: the new fixture tests/fixtures/background/agent-view-settings-120x40.json exists and names 2.1.358.
- [ ] AC2 Given `defaultToAgentsView` true in the user's state file, when `ryuzi` starts on a terminal as recorded, then the agent view opens, and Escape leaves it as recorded. With a prompt, in print mode or with the view switched off (R52) the start is as today. Verify: a test per case compares the fixture.
- [ ] AC3 Given `leftArrowOpensAgents` false, then Left on an empty composer moves nothing and the footer shows no `← for agents`. Unset or true, the hint shows when the recording has it. Verify: tests compare the fixture.
- [ ] AC4 Given `/config`, then both rows stand where the recording has them and change the keys. Verify: a test sets each row and reads the file. f09-settings-and-policy/24 builds the panel's other rows; when it has not landed, the two rows are added to the panel as it is.
- [ ] AC5 The ledger row of R83 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- A folder that nobody trusted: the trust question comes first.
- A project's settings file cannot set either key.

## Scope

Owns: agent-view/settings.
Touches shared: the start of the shell and its footer.
Out of scope: the keys of the view itself (114); `disableAgentView` (R52).

## Open questions

None.
