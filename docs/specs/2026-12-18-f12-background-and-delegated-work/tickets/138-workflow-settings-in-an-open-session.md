---
id: f12-background-and-delegated-work/138
type: story
title: "A changed workflow setting acts in the open Session, and a rule stops at xargs"
status: ready-for-agent
blocked_by: []
covers: [R66, R67, R68]
areas: [workflow/live-settings]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 138: A changed workflow setting acts in the open Session, and a rule stops at xargs

## Outcome

A person who turns workflows off, or chooses another size for them, while a Session is open gets it without a new start. A workflow's agent that may run `rm` may not run it through `xargs`. Demo path: open `ryuzi`, set `workflowSizeGuideline` to `small` in the settings file and read the next request.

## Why

Four points are read from the source or changed after 2.1.337. Spec: f12-background-and-delegated-work R66, R67, R68.

- The reference tells the Model of a new size during a Session, as an attachment `workflow_size_guideline_change` (chunk-619fhr2y.js, `DSd`). In Ryuzi a new size holds from the next start on.
- What the tool, the named commands and the bundled one do when `enableWorkflows` or `disableWorkflows` changes during a Session is not recorded. Ryuzi keeps the tool as it was at the start, and the commands follow at their next reload.
- The caps of 25 agents and 1,500,000 tokens, and the projection before the first reply, are read from the source (chunk-7efwbsvy.js, `uQ`). `tests/fixtures/background/workflow-size-warning-120x40.json` leaves them out.
- 2.1.347: "Changed (breaking) Bash allow rules such as `Bash(rm *)` and `Bash(sed *)` to no longer cover those commands when `xargs` runs them". Ryuzi's rules for the Session stop there. The list of commands that a workflow gives its agent does not: a prefix or a wildcard of it also admits the command behind `xargs` (`admits` in `crates/ryuzi-engine/src/domain/permission/clamp/matching.rs`), as `tests/fixtures/background/workflow-agent-clamp-print.json` recorded on 2.1.337.

## Interfaces

Consumes (exists at this ticket's base):
- The Workflow tool, its switches, its size warning and the list of commands of a workflow's agent (existing), and the reading of changed settings files in an open Session (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when an open shell's user settings get another `workflowSizeGuideline`, the value that it had, and `disableWorkflows` `true` and then `false`, each between two prompts, then the requests, the offered tools, the command list and what `/workflows` shows are recorded. When a workflow starts 24, 25 and 26 agents, and when its replies reach 1,500,000 tokens before and after the first reply of an agent, then the warning's rows are recorded at 120 and at 60 columns. Verify: the new fixture tests/fixtures/background/workflow-live-settings-120x40.json exists and names 2.1.358.
- [ ] AC2 Given the reference build in print mode, when a workflow gives its agent the tools `Bash(echo *)`, `Bash(rm:*)` and `Bash(ls)`, and the agent calls each command alone, behind `xargs`, behind `xargs -n1` and behind a pipe into `xargs`, then the calls that ran and the refusals are recorded. Verify: the new fixture tests/fixtures/background/workflow-clamp-xargs-print.json exists and names 2.1.358.
- [ ] AC3 Given another size, then the next request tells the Model of it once, at the recorded place, with the facts of the recording in Ryuzi's words (ADR 0025). Given the same size again, then nothing is told. Verify: a test reads the requests.
- [ ] AC4 Given workflows turned off or on during a Session, then the tool, the named commands and `/deep-research` are offered, refused or gone as recorded, and a run that is at work goes on or ends as recorded. Verify: a test compares the offer and the command list.
- [ ] AC5 Given the numbers of AC1, then the warning stands from the recorded agent and token on, in its long and its short form. Verify: tests compare the rows.
- [ ] AC6 Given the calls of AC2, then the same ones run and the same ones are refused, with the recorded part of the command named. Verify: a test compares the fixture, in place of the case `echo a | xargs echo` where 2.1.358 differs.
- [ ] AC7 The ledger rows of R66, R67 and R68 name the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. The gap of R67 and R68 then names managed settings alone (f09-settings-and-policy/26) and, for R68, the row of `/config` (f09-settings-and-policy/24). Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec for the open Session, and AS3 for the print runs.

## Edge cases to pin

- A settings file that is broken for a moment between two prompts: the last good value holds, as for other settings (F09).
- A guideline that a project's file sets in an untrusted Workspace changes nothing.

## Scope

Owns: workflow/live-settings.
Touches shared: the reading of settings files in an open Session (F09) and the clamp of a workflow's agent.
Out of scope: the panel of `/config` (f09-settings-and-policy/24), managed settings (f09-settings-and-policy/26), Ultracode (130), and the refusal's words for `xargs` outside workflows (f08-actions-and-tools/34).

## Open questions

None.
