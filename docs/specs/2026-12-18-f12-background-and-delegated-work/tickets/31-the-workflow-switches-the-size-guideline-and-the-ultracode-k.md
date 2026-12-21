---
id: f12-background-and-delegated-work/31
type: story
title: "The workflow switches, the size guideline and the ultracode keyword"
status: ready-for-agent
blocked_by: [43, 44, 53]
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

A user can turn the workflows feature on or off with a setting or a variable, choose the size a written workflow aims for, and ask for workflow orchestration with the word `ultracode` or the `ultracode` setting. Demo path: in print mode, set `RYUZI_DISABLE_WORKFLOWS` and see that the Workflow tool is no longer offered. Then clear it, set `workflowSizeGuideline` to `small` and inspect the next request for the guideline. Then write a prompt with `ultracode` and see the request change.

## Why

The open work of R67, R68, R70. Spec: f12-background-and-delegated-work R67, R68, R70.

## Interfaces

Consumes (exists at this ticket's base):
- `Workflow` (from 43), the tool that the switches turn on and off and whose guidance the recording locates.
- `workflow agent calls share a run limit and return their results to the script` (from 44)
- `the shell offers Workflow and presents its approval and completion` (from 53)
- The settings keys `enableWorkflows`, `disableWorkflows`, `workflowSizeGuideline`, `workflowKeywordTriggerEnabled` and `ultracode`, which Ryuzi's settings reader already accepts without acting on them (existing, `crates/ryuzi-engine/src/adapters/output/settings.rs`).
- `/workflows` as a name in the slash-command list (existing, `apps/cli/tests/terminal_discovery.rs`).
Produces (exact, because the ledger builds on it):
- `the workflows switch`: the Workflow tool is offered, and `/workflows` is listed, only while workflows are on.

## Acceptance criteria

- [ ] AC1 Given print mode, when `RYUZI_DISABLE_WORKFLOWS` is a true value, or `RYUZI_WORKFLOWS` is a false value, or the user settings hold `disableWorkflows` true or `enableWorkflows` false, then the request does not offer `Workflow`. Given `RYUZI_WORKFLOWS` true or `enableWorkflows` true, then it does. Where the four disagree, the winner is the one the recording shows. Verify: an AS3 test with the mock Provider, against a new recording of the reference under `tests/fixtures/background/` that runs each case through the harness's `env` and `user_settings`. The recording sets `CLAUDE_CODE_WORKFLOWS` and `CLAUDE_CODE_DISABLE_WORKFLOWS` and Ryuzi's test sets the `RYUZI_` names (ADR 0004); the settings keys keep their names. The test compares the tool names of each request.
- [ ] AC2 Given the shell with workflows off by any of the four, then `/workflows` is not listed in the slash menu, and typing it gives the recorded answer. Check a prepared named workflow command under the same gate (`chunk-g2z69syr.js`, `v`) when 58 is present. Otherwise keep that case in R67’s gap. Given workflows on, then `/workflows` is listed as `menu.entries` in `tests/fixtures/discovery/slash-menu-120x40.json` records. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the off case.
- [ ] AC3 Record `workflowSizeGuideline` unset, `small`, `medium`, `large` and `unrestricted`. The local targets are fewer than 10, 5, 10 and 50 agents respectively, then no guideline (`chunk-2d8h3gy6.js`, `n4d` and `chunk-619fhr2y.js`, `m9o`). Verify: AS3 inspect the entire request for each case. Put Ryuzi’s guidance where the recording puts it, whether in the Workflow description or another message. If absent, emit none and report that outcome. Compare placement, default versus configured status, count and absence by facts (ADRs 0025 and 0079).
- [ ] AC4 Given `RYUZI_WORKFLOW_SIZE_WARNING_AGENTS` and `RYUZI_WORKFLOW_SIZE_WARNING_TOKENS` (integers of at least 1) set low, when a Workflow call would run more agents or use more tokens than a threshold, then Ryuzi shows the warning where and as the recording shows. Given a value below 1 or not a number, then it is treated as the recording shows. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`, which sets `CLAUDE_CODE_WORKFLOW_SIZE_WARNING_AGENTS` and `CLAUDE_CODE_WORKFLOW_SIZE_WARNING_TOKENS`. Also record a separate shell case for each threshold (`chunk-7efwbsvy.js`, WORKFLOW_SIZE_WARNING_AGENTS). Compare any screen warning verbatim at AS2 and the threshold and size in Model prose as facts.
- [ ] AC5 Given a print prompt that contains the word `ultracode`, then the request carries an added text that opts the turn into the Workflow tool, and with `workflowKeywordTriggerEnabled` false in the user settings it does not. The text is Ryuzi's own wording, and it carries one fact: the Model is to use the Workflow tool for this turn. The recording also gives the result for `Ultracode` and for `ultracoder`. Verify: an AS3 test against a new recording of the reference under `tests/fixtures/background/`. If the recording shows that print mode adds nothing, the same cases are recorded in the shell and compared on its requests.
- [ ] AC6 Given `ultracode` true in the settings of a launch (the way the recording shows that works: `--settings` or the user settings) and workflows on, then every main request of the Session carries a standing instruction to orchestrate the work with the Workflow tool at any effort level. Given the setting false or unset, or workflows off, then none. Verify: an AS3 test against the same recording as AC5, with the Model that recording uses. The instruction is Ryuzi's own wording and the test asserts that fact.
- [ ] AC7 The ledger rows of R67, R68 and R70 name their new proof and carry the state that the root spec's rules give. Keep partial gaps for missing F09 managed settings and F02 or F04 controls where needed. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

The family spec's Testing decisions: an AS3 test with the mock Provider (requests, tool results and stream records), and an AS2 test on conhost for AC2. The tool names, the variable and setting names, and the short functional texts match the recording word for word. A tool description, the added texts and the size warning are compared by the facts they carry (ADR 0025, ADR 0079).

## Edge cases to pin

- `RYUZI_WORKFLOWS` unset, true and false are three cases: the reference reads it as a tri-state.
- `RYUZI_WORKFLOW_SIZE_WARNING_AGENTS` and `RYUZI_WORKFLOW_SIZE_WARNING_TOKENS` are integers of at least 1 in the reference.

## Scope

Owns: workflow-switches, and the state and proof of the ledger rows of R67, R68 and R70.
Touches shared: the Workflow tool's offer and description (43), and the slash-command list (one gate on `/workflows`).
Out of scope: `skipWorkflowUsageWarning` (deferred, R69), `/effort ultracode` and its toggle in the effort panel (F04 R34 and F02 R57; ADR 0061 leaves Ultracode unavailable in the effort panel, and its message stays), the `/config` rows for the workflow switches, a switch set by managed settings or by an organization policy (the reference's managed-settings cases are measured only in the container of ADR 0078, and F09 owns them), the defaults that depend on a Pro plan (Ryuzi has no plan), and the Models that support ultracode beyond the one the recording uses (this ticket adds none; the ledger row's gap names the rest, root spec D37).

## Hints (may be stale)

- The reference's gate for the tool and for `/workflows` is one function, `pS()` (`chunk-2d8h3gy6.js`, with `W()` for the variable `CLAUDE_CODE_WORKFLOWS` and the flag `tengu_workflows_enabled`, default true). The guideline values and their agent counts are in the description of `workflowSizeGuideline` (`chunk-w5hzhzjk.js`). Both say that an unset guideline means `medium`, or `small` on a Pro plan.
- The variables' types are in `chunk-gw03y702.js`: `CLAUDE_CODE_WORKFLOWS` is a tri-state, `CLAUDE_CODE_DISABLE_WORKFLOWS` a boolean, and the two size warning variables integers of at least 1.
- `ultracode_is_unavailable_and_s_accepts_max` in `apps/cli/src/adapters/input/tui/tests/effort_panel.rs` pins the effort panel's message and must keep passing.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
