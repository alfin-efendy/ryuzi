---
id: f12-background-and-delegated-work/31
type: story
title: "The workflow switches, the size guideline and the ultracode keyword"
status: ready-for-agent
blocked_by: [30]
covers: [R67, R68, R70]
areas: [workflow-switches]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: The workflow switches, the size guideline and the ultracode keyword

## Outcome

A user can turn the workflows feature on or off with a setting or a variable, choose the size a written workflow aims for, and ask for workflow orchestration with the word `ultracode` or the `ultracode` setting. Demo path: in print mode, set `RYUZI_DISABLE_WORKFLOWS` and see that the Workflow tool is no longer offered. Then clear it, set `workflowSizeGuideline` to `small` and see the Workflow tool's description change. Then write a prompt with `ultracode` and see the request change.

## Why

The open work of R67, R68, R70. Spec: f12-background-and-delegated-work R67, R68, R70.

## Interfaces

Consumes (exists at this ticket's base):
- `Workflow` (from 30), the tool that the switches turn on and off and whose description carries the size guideline.
- The settings keys `enableWorkflows`, `disableWorkflows`, `workflowSizeGuideline`, `workflowKeywordTriggerEnabled` and `ultracode`, which Ryuzi's settings reader already accepts without acting on them (existing, `crates/ryuzi-engine/src/adapters/output/settings.rs`).
- `/workflows` as a name in the slash-command list (existing, `apps/cli/tests/terminal_discovery.rs`).
Produces (exact, because the ledger builds on it):
- `the workflows switch`: the Workflow tool is offered, and `/workflows` is listed, only while workflows are on.

## Acceptance criteria

- [ ] AC1 Given print mode, when `RYUZI_DISABLE_WORKFLOWS` is a true value, or `RYUZI_WORKFLOWS` is a false value, or the user settings hold `disableWorkflows` true or `enableWorkflows` false, then the request does not offer `Workflow`. Given `RYUZI_WORKFLOWS` true or `enableWorkflows` true, then it does. Where the four disagree, the winner is the one the recording shows. Verify: an AS3 test with the mock Provider, against a new recording of the reference under `tests/fixtures/background/` that runs each case through the harness's `env` and `user_settings`. The recording sets `CLAUDE_CODE_WORKFLOWS` and `CLAUDE_CODE_DISABLE_WORKFLOWS` and Ryuzi's test sets the `RYUZI_` names (ADR 0004); the settings keys keep their names. The test compares the tool names of each request.
- [ ] AC2 Given the shell with workflows off by any of the four, then `/workflows` is not listed in the slash menu, and typing it gives the recorded answer. Given workflows on, then it is listed as `tests/fixtures/discovery/slash-menu-120x40.json` records. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the off case.
- [ ] AC3 Given `workflowSizeGuideline` unset, `small`, `medium`, `large` and `unrestricted`, then the `Workflow` description carries a size guideline for fewer than 10 agents, fewer than 5, fewer than 10, fewer than 50 and none, in that order. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/` that offers the tool under each value. The description is prose sent to the Provider, so it is Ryuzi's own wording (ADR 0025, ADR 0079): the test asserts the number in the guideline sentence and its absence for `unrestricted`, and compares the other parts of the description not at all.
- [ ] AC4 Given `RYUZI_WORKFLOW_SIZE_WARNING_AGENTS` and `RYUZI_WORKFLOW_SIZE_WARNING_TOKENS` (integers of at least 1) set low, when a Workflow call would run more agents or use more tokens than a threshold, then Ryuzi shows the warning where and as the recording shows. Given a value below 1 or not a number, then it is treated as the recording shows. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`, which sets `CLAUDE_CODE_WORKFLOW_SIZE_WARNING_AGENTS` and `CLAUDE_CODE_WORKFLOW_SIZE_WARNING_TOKENS`. The warning's facts (which threshold, the size) are asserted, and its words are Ryuzi's own.
- [ ] AC5 Given a print prompt that contains the word `ultracode`, then the request carries an added text that opts the turn into the Workflow tool, and with `workflowKeywordTriggerEnabled` false in the user settings it does not. The text is Ryuzi's own wording, and it carries one fact: the Model is to use the Workflow tool for this turn. The recording also gives the result for `Ultracode` and for `ultracoder`. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`. If the recording shows that print mode adds nothing, the same cases are recorded in the shell and compared on its requests.
- [ ] AC6 Given `ultracode` true in the settings of a launch (the way the recording shows that works: `--settings` or the user settings) and workflows on, then every main request of the Session carries a standing instruction to orchestrate the work with the Workflow tool at any effort level. Given the setting false or unset, or workflows off, then none. Verify: an AS3 test against the same recording as AC5, with the Model that recording uses. The instruction is Ryuzi's own wording and the test asserts that fact.
- [ ] AC7 The ledger rows of R67, R68 and R70 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider (requests, tool results and stream records), and an AS2 test on conhost for AC2. The tool names, the variable and setting names, and the short functional texts match the recording word for word. A tool description, the added texts and the size warning are compared by the facts they carry (ADR 0025, ADR 0079).

## Edge cases to pin

- `RYUZI_WORKFLOWS` unset, true and false are three cases: the reference reads it as a tri-state.
- `RYUZI_WORKFLOW_SIZE_WARNING_AGENTS` and `RYUZI_WORKFLOW_SIZE_WARNING_TOKENS` are integers of at least 1 in the reference.

## Scope

Owns: workflow-switches, and the state and proof of the ledger rows of R67, R68 and R70.
Touches shared: the Workflow tool's offer and description (30), and the slash-command list (one gate on `/workflows`).
Out of scope: `skipWorkflowUsageWarning` (deferred, R69), `/effort ultracode` and its toggle in the effort panel (F04 R34 and F02 R57; ADR 0061 leaves Ultracode unavailable in the effort panel, and its message stays), the `/config` rows for the workflow switches, a switch set by managed settings or by an organization policy (the reference's managed-settings cases are measured only in the container of ADR 0078, and F09 owns them), the defaults that depend on a Pro plan (Ryuzi has no plan), and the Models that support ultracode beyond the one the recording uses (this ticket adds none; the ledger row's gap names the rest, root spec D37).

## Hints (may be stale)

- The reference's gate for the tool and for `/workflows` is one function, `pS()` (`chunk-2d8h3gy6.js`, with `W()` for the variable `CLAUDE_CODE_WORKFLOWS` and the flag `tengu_workflows_enabled`, default true). The guideline values and their agent counts are in the description of `workflowSizeGuideline` (`chunk-w5hzhzjk.js`). Both say that an unset guideline means `medium`, or `small` on a Pro plan.
- The variables' types are in `chunk-gw03y702.js`: `CLAUDE_CODE_WORKFLOWS` is a tri-state, `CLAUDE_CODE_DISABLE_WORKFLOWS` a boolean, and the two size warning variables integers of at least 1.
- Record only through the measurement harness (print mode and a terminal, on loopback; its rules are in its `TASK-HEADER.md`). It cannot set managed settings or an organization policy.
- `ultracode_is_unavailable_and_s_accepts_max` in `apps/cli/src/adapters/input/tui/tests/effort_panel.rs` pins the effort panel's message and must keep passing.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
