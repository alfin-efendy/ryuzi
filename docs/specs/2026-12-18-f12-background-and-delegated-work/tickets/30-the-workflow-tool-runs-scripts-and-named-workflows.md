---
id: f12-background-and-delegated-work/30
type: story
title: "The Workflow tool runs scripts and named workflows"
status: draft               # waits for the three open questions below
blocked_by: []
covers: [R66]
areas: [workflow-tool]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: The Workflow tool runs scripts and named workflows

## Outcome

A Model can run a workflow: a JavaScript script that orchestrates sub-agents, given inline, by path or by the name of a file in the workflows folder, with arguments, and it can resume an earlier run. The run is a background task that tells its end. Demo path: in print mode, with an allow rule for the Workflow tool, a Model calls Workflow with a script that runs one agent. The call answers at once with a run id, and a later request carries the notification with the run's result. A second call with `resumeFromRunId` resumes a run.

## Why

The open work of R66. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- The background task path of `Actions`: a task that starts, runs after the launching Turn and tells its end as the prompt of a Turn of its own (existing, ADR 0072, `apps/cli/tests/print/agents.rs`).
- The sub-agent runner behind the Agent tool, which a workflow's agents use (existing, `crates/ryuzi-engine/src/application/tools/agent.rs`).
- The permission flow with rules of the form `Tool(content)` (existing, ADR 0025).
- The print tool list in its recorded order (existing, `apps/cli/tests/common/mod.rs`, `OFFERED`).
Produces (exact, because 31 and 32 build on it):
- `Workflow`: an eager tool, offered in every print request after `ToolSearch` and before `Write`, that takes the strings `script`, `name`, `description`, `title`, `scriptPath` and `resumeFromRunId` and the untyped `args`.
- `a workflow run`: a launch answers with `status` `async_launched` and `taskType` `local_workflow`, and with a `runId` that is `wf_` followed by 12 characters.
- `the workflow run list`: each run is a background task of type `local_workflow` that the Session lists with its `runId`, its title and its state.

## Acceptance criteria

- [ ] AC1 Given a print request, then `Workflow` is offered after `ToolSearch` and before `Write`, with `script`, `name`, `description`, `title`, `scriptPath` and `resumeFromRunId` as strings and `args` with no type, and no required member. Verify: an AS3 test with the mock Provider, against the `Workflow` entry of `tests/fixtures/background/subagent-offer-print.json`. The tool's description is Ryuzi's own wording (ADR 0025, ADR 0079). The test compares it only by the facts it carries: the tool runs a script or a named workflow, and it can resume a run.
- [ ] AC2 Given an allow rule for `Workflow` and a call with an inline `script` that runs one agent, then the call answers at once with `status` `async_launched`, `taskType` `local_workflow`, a `runId` of `wf_` and 12 characters, and the run's title from the script's `meta` block. The agent's request reaches the Provider after the launching Turn, and a task notification carries the run's result to a later request. Verify: an AS3 test with the mock Provider, against a new recording of the reference under `tests/fixtures/background/`, which compares the requests, the tool results and the stream records. The notification's long guidance is compared by the facts it carries, and its short functional parts word for word.
- [ ] AC3 Given scripts that use each function and block the reference's tool description names for a script (among them `l()`, `pipeline()`, `phase()` and the `meta` block), then each run makes the requests and the results the recording shows. Scripts written for the reference run unchanged. Verify: an AS3 test against the same recording as AC2, and unit tests of the script runner, one per function.
- [ ] AC4 Given a call with `args` set to a JSON value, then the script reads that value as the recording shows. Verify: an AS3 test against the same recording as AC2.
- [ ] AC5 Given a file in `.ryuzi/workflows/` of the Workspace (the reference reads `.claude/workflows/`, ADR 0005) and a call with its `name`, then the file's script runs. Given a `name` that no file has, then the result is the recorded refusal that names the available workflows. Given no `script`, `name` or `scriptPath`, then the refusal's text includes `Must provide script, name, or scriptPath`. Verify: an AS3 test against the same recording as AC2, with the file's format as the recording shows it.
- [ ] AC6 Given a call with `scriptPath` naming a readable file, then that file's script runs and the answer's `scriptPath` is the persisted path the recording shows. Given a path outside the readable set, then the call is refused as the recording shows. Verify: an AS3 test against the same recording as AC2.
- [ ] AC7 Given a call with `resumeFromRunId` naming an earlier run and that run's original script, then the run continues under the same `runId`. Given a changed script, then the call is refused with the recorded text, which says that a run can only be resumed with its original script file, unedited. Given a `runId` that is not of the form `wf_` and 12 characters or names no run, then the call is refused as the recording shows. Verify: an AS3 test against the same recording as AC2.
- [ ] AC8 Given a `script` with a syntax error, then no run starts and the result begins `Workflow script has a syntax error and was not launched:`. Given a script that is not a valid workflow, then the result begins `Invalid workflow script:`. Verify: an AS3 test against the same recording as AC2. Both texts are the reference's own (`chunk-8d7sd4x9.js`) and are compared word for word.
- [ ] AC9 Given no allow rule, then the call is refused as any call that needs approval is in print mode, it is listed in `permission_denials`, and no run starts. Given a deny rule `Workflow(<name>)` and a call with that `name`, then the result is `Workflow <name> blocked by permission rules`. Given an allow rule `Workflow(<name>)`, then the call with that `name` runs. Verify: an AS3 test against the same recording as AC2.
- [ ] AC10 Given `RYUZI_WORKFLOW_PREFIX_STAGGER_MS` (an integer of at least 0) and `RYUZI_WORKFLOW_SUBAGENT_MODEL`, then the agents of a run start and are sent to the Model as the recording shows for the reference's `CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS` and `CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL` (ADR 0004). Verify: an AS3 test against the same recording as AC2.
- [ ] AC11 Given the shell, then its request offers `Workflow`, and a call under an allow rule runs, with the transcript rows for the call and for the run's end that the recording shows. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the reference under `tests/fixtures/background/`.
- [ ] AC12 The ledger row of R66 names its new proof and carries the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider (requests, tool results and stream records), unit tests of the script runner, and an AS2 test on conhost for AC11. The tool name, the input members and types, and the short functional texts match the recording word for word. The tool description and the long guidance in a result are compared by the facts they carry (ADR 0025, ADR 0079).

## Edge cases to pin

- A script that throws after one agent has run.
- A `scriptPath` with a control character in the file, which the reference refuses with its own text.

## Scope

Owns: workflow-tool, and the state and proof of the ledger row of R66.
Touches shared: the tool table, the print tool-list pin `OFFERED`, and the tests that pin the shell's tool list.
Out of scope: the switches, the size guideline and the `ultracode` keyword (31), `/workflows` (32), the variable that limits the tool to named workflows (`CLAUDE_WORKFLOW_NAME_ONLY`, deferred with R72), runs on a remote host (the `remote_agent` task type), the approval prompt that a Workflow call raises in the shell, and the number of agents that run at once (open question 1).

## Hints (may be stale)

- The reference's tool is `chunk-8d7sd4x9.js` (`checkPermissions` returns an ask with the message `Review dynamic workflow before running` when no rule allows the call). The run id is made as `wf_` and the first 12 characters of a generated id.
- Record only through the measurement harness (print mode and a terminal, on loopback; its rules are in its `TASK-HEADER.md`). The workflow's agents are answered from the mock's shared queue. Use an allow rule in `local_settings` to avoid the approval prompt. The harness cannot show remote runs.
- `crates/ryuzi-engine/src/adapters/output/anthropic.rs` already maps the tool's name.
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

- Do the agents of one workflow run at the same time, as the reference does under `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS` (an integer from 1 to 256), or one after another, as ADR 0072 runs sub-agents? Running them one after another leaves that variable and a script's parallel stage with no effect, and is a new deliberate difference. Waits for the owner.
- Which engine runs the script (a JavaScript engine embedded in the Rust program is new to the repository), and where is the choice recorded? Waits for the owner.
- Does Ryuzi ship built-in named workflows? The reference resolves a `name` to its bundled workflows before the workflows folder (`bundledWorkflows` in `chunk-rrf8608y.js`), and R66 names only the folder. Waits for the owner, and for the spec.
