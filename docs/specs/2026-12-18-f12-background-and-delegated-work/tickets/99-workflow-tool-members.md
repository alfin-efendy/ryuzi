---
id: f12-background-and-delegated-work/99
type: story
title: "Name every agent option in the Workflow tool's description"
status: ready-for-agent
blocked_by: [49, 54]
covers: [R66]
areas: [workflow-tool-text]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 99: Name every agent option in the Workflow tool's description

## Outcome

The Model learns that a workflow's agent can have a type and fewer tools, and that a run of the last Session was stopped. Demo path: ask for a workflow whose agents only read, and see `agentType` or `disallowedTools` in its script.

## Why

Ryuzi's scripts take `agentType`, `disallowedTools` and `bashCommandClamp`, but the description the Model reads names none of them, so no Model uses them. A resumed Session does not tell the Model of a run that its earlier process stopped. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- Agent types and tool rules in a script (from 49).
- The resume of a run in a Session (from 54).
Produces (exact, because later tickets and the ledger build on it):
- `the Workflow description names agentType, disallowedTools and bashCommandClamp`

## Acceptance criteria

- [ ] AC1 The Workflow tool's description says in Ryuzi's words (ADR 0025, ADR 0079) what the three options of agent() do, with the facts the engine checks. Verify: a test of the offered description that finds each name, and a script in `apps/cli/tests/print/workflow_agent_types.rs` written as the description says.
- [ ] AC2 The launch result points the Model to `/workflows` in the shell, where the panel exists. Print mode has no panel, so its result does not name it, and the report names that difference from the recording. Verify: a test in each Client.
- [ ] AC3 A resumed Session tells the Model once of a run that did not finish before the earlier process ended, with the status and summary that `workflow-resume-print.json` records. Verify: a test in `apps/cli/tests/print/workflow_resume.rs`.
- [ ] AC4 The ledger row of R66 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The print Client against the offline Provider.

The recording exists; do not record again. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: workflow-tool-text.
Touches shared: the Session's notifications at a resume.
Out of scope: the script API itself; plugin workflows (F10); a `workflow-authoring` skill.

## Hints (may be stale)

- The text is `SPEC` in `crates/ryuzi-engine/src/application/tools/workflow.rs`.
- The recorded summary ends `didn't finish before the previous session ended`.

## Open questions

None.
