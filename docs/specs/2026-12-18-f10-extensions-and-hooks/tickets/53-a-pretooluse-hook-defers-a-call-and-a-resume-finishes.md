---
id: f10-extensions-and-hooks/53
type: story
title: "A PreToolUse hook defers a call and a resume finishes it"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [hooks/defer]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 53: A PreToolUse hook defers a call and a resume finishes it

## Outcome

A PreToolUse hook that answers `defer` ends a print run with the call kept in its result, and the run that resumes the Session asks the hook again and finishes the call. Demo path: run `-p` with a hook that defers a Bash call, read the JSON result, then run `--resume` with a hook that allows it.

## Why

`permissionDecision` `defer` is one of the four answers of the reference (chunk-56csbrsp.js), and a program that drives print mode uses it to ask somebody outside. Ryuzi reads it like no answer, so the call goes on to the permission rules. Spec: f10-extensions-and-hooks R5.

Two faults of the reference were fixed in 2.1.349, and Ryuzi does not copy them. When a hook deferred several calls of one reply, the others were lost; now "the first stays deferred, and Claude is told to retry the others". And a resume ran the call but gave the Model an error when the same reply had made other calls.

## Interfaces

Consumes (exists at this ticket's base):
- The PreToolUse hook and its decisions in print mode and in the shell (existing).
- `--resume` in print mode, and the Session journal (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a PreToolUse hook answers `defer`, then these cases are recorded with their output in the text, json and stream-json formats, the exit status, the requests and the journal records: one call; two calls of one reply that are both deferred; one that is deferred beside one that runs; each of them resumed with a hook that allows, that denies and that defers again; a resume in which the tool is no longer offered, once more with `CLAUDE_CODE_DROP_UNAVAILABLE_DEFERRED_TOOL` set; a resume with `CLAUDE_CODE_DISABLE_DEFERRED_TOOL_RESUME` set; and a hook that defers in the shell and inside a sub-agent. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixtures tests/fixtures/extensions/pretooluse-defer-print.json and tests/fixtures/extensions/pretooluse-defer-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given a hook that defers a call in a print run, then the tool does not run, no further request is sent, and the result has `stop_reason` `tool_deferred` and a `deferred_tool_use` with the call's id, name and input, in the recorded form and with the recorded exit status. Verify: a test at AS1 for each output format compares the fixture.
- [ ] AC3 Given two calls of one reply that are deferred, then the first is the one in the result, and the Session holds a result for the other that asks the Model to make the call again. Verify: a test at AS1 compares the result and the resumed request.
- [ ] AC4 Given `--resume` of such a Session, then the hook is asked about the deferred call first, and with an allow the call runs and its result reaches the Model before the new prompt's Turn, also when the same reply had made other calls. Verify: a test at AS1 compares the requests and the effect in the workspace.
- [ ] AC5 Given a resume whose hook denies or defers again, or whose tool is gone, then the run ends as recorded; the last has `terminal_reason` `tool_deferred_unavailable`. Given `RYUZI_DROP_UNAVAILABLE_DEFERRED_TOOL` or `RYUZI_DISABLE_DEFERRED_TOOL_RESUME` (ADR 0004; f08/R22 lists both), then the resume drops the call or leaves it as the fixture shows for the variable. Verify: a test at AS1 for each case compares the fixture.
- [ ] AC6 Given a hook that defers in the shell or inside a sub-agent, then it acts as recorded. Verify: a test at AS2 and one at AS1 compare the fixtures.
- [ ] AC7 The ledger row of R5 cites the new fixtures and tests and loses `defer` from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and one profile for both runs, observed through stdout, the exit status, the requests, the journal and the workspace. AS2 on conhost for the shell.

The sentence that asks the Model to make a call again is Ryuzi's own wording where it is long (ADR 0025), and is compared by the call it names.

## Edge cases to pin

- A hook that defers against an allow rule, a deny rule and another hook's deny: the recorded order decides.
- `--no-session-persistence` with a deferred call: nothing can be resumed, and the result says what the fixture says.
- A run that ended with a deferred call leaves no lock on the Session, so that the resume can write it (ADR 0010).

## Scope

Owns: hooks/defer.
Touches shared: the result record of print mode, whose shape is F01's, and the Session journal (F06).
Out of scope: `ask`, `updatedInput` and `additionalContext` of the same event (05), and a call that a client is asked about over the control protocol (F11).

## Open questions

None.
