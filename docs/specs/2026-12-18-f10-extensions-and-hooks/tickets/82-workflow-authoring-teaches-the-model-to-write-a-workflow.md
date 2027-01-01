---
id: f10-extensions-and-hooks/82
type: story
title: "workflow-authoring teaches the Model to write a workflow"
status: ready-for-agent
blocked_by: [25]
covers: [R42]
areas: [skills/workflow-authoring]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 82: workflow-authoring teaches the Model to write a workflow

## Outcome

The Model loads the skill `workflow-authoring` before it writes a workflow script, and every other request gets shorter, because the long guidance leaves the Workflow tool's description. Demo path: print a Turn and compare the length of the Workflow tool's description before and after; then let the Model load the skill and read the script rules.

## Why

The reference keeps the script rules in a bundled skill and tells the Model in the tool's description to load it first. Ryuzi has no such skill, so its Workflow description carries all of it in each request (`SPEC` in `crates/ryuzi-engine/src/application/tools/workflow.rs`). Three rows of F12 name the missing skill in their gaps: R66, R70 and R80. Spec: f10-extensions-and-hooks R42, ADR 0109.

By static reading of 2.1.337 (chunk-kfgqz0ke.js, and chunk-tczzfxcc.js, `TVl` and `wea`):

- The skill is for a person and for the Model, while workflows are on. A project cannot put a skill of this name in its place.
- It holds the script interface, its traps, the resume of a run, the part on Ultracode, patterns for good results, and worked examples. It says that it does not itself allow a run.
- Where no skill can be loaded, the tool's description carries the same text.
- The refusal of a script that does not parse ends with a hint to load the skill.

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- The Workflow tool with its description, its refusals, the workflow commands and the Ultracode instruction (existing, F12).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then the requests are recorded for: a fresh profile; `/workflow-authoring`; a Skill call of it; the Skill tool taken away with `--disallowedTools Skill`; `disableBundledSkills`; workflows off; a skill of that name in the project; a script that does not parse; and the `ultracode` setting on. The prose is kept as its length and the names that it holds. Verify: the new fixture tests/fixtures/extensions/workflow-authoring-skill-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the skill, then it is listed, loaded and closed to a project's skill of the same name as recorded, and it is gone with workflows off. Verify: a test at AS1 for each case.
- [ ] AC3 Given the skill's body, then it holds in Ryuzi's words every fact about scripts that Ryuzi's Workflow description holds today, with two worked examples that the engine accepts. Verify: a unit test runs both examples through the validation of scripts, and the tests of `apps/cli/tests/print/workflow_model.rs` and `apps/cli/tests/print/workflow_agent_types.rs` find their facts in the body.
- [ ] AC4 Given a Session that can load the skill, then the Workflow tool's description says when a run is allowed and points to the skill, and holds none of the script rules. Given one that cannot, then the description holds them. Verify: a test at AS1 for both compares the facts.
- [ ] AC5 Given a script that does not parse, a workflow command and the Ultracode instruction, then each names the skill where the recording does, and names none where the skill cannot be loaded. Verify: a test at AS1 for each.
- [ ] AC6 The skill was tried on a real Model on one task: "use a workflow to check each of these three files for a missing license line". The script that the Model writes after the load runs without a refusal. Verify: manual: the pull request names the Model and holds the script. The run needs the owner's yes.
- [ ] AC7 The ledger row of R42 cites the new fixture and tests and loses the skill from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs, observed through the requests.

## Edge cases to pin

- A sub-agent without the Skill tool but with the Workflow tool gets the long description.
- The prompt cache: the description does not change in the middle of a conversation when a skill is switched off; it changes with the next start.

## Scope

Owns: skills/workflow-authoring.
Touches shared: the Workflow tool's description and refusals (F12).
Out of scope: the script interface itself (F12), and the notice and the switch of Ultracode (f12-background-and-delegated-work/130).

## Open questions

None.
