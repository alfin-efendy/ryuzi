---
id: f12-background-and-delegated-work/54
type: story
title: "Resume an earlier workflow in the same Session"
status: ready-for-agent
blocked_by: [46, 47, 59]
covers: [R66]
areas: [workflow-resume]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 54: Resume an earlier workflow in the same Session

## Outcome

A caller can reuse completed work after editing a script. Demo path: change the second of three prompts and compare which agents run again.

## Why

Only reusable results from the same run should skip a call. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `permission-checked scriptPath reads and Session script persistence` (from 46)
- `a Session run journal and per-call cache with fork, slot and join keys` (from 47)
- `TaskStop cancels a local_workflow Task and tracks its workers until exit` (from 59)
Produces (exact, because later tickets and the ledger build on it):
- `same-Session resume with one list entry per run id`

## Acceptance criteria

- [ ] AC1 Accept `resumeFromRunId` for a settled run in this Session with the recorded inputs. Reuse its id and keep one entry in the run list. Refuse a missing run, another Session's id, malformed id, running run or one still exiting. The running refusal names TaskStop and the active Task id (`chunk-8d7sd4x9.js`, `pa` from `chunk-8nkxfv5j.js`). Verify: stop with 59, compare the running and still-exiting refusals by their facts and retry successfully after exit. Record malformed and well-formed unknown ids at AS3. Test the other states at AS4 with real generated ids (`chunk-1f6nf5nf.js` `Vht`, `chunk-8d7sd4x9.js` resume checks and `chunk-gwsjqgy4.js` journal restore).
- [ ] AC2 Replay valid cached results until the first changed, failed or absent call. Run that suffix live. Preserve the source exception for a started but unfinished call that can retry without invalidating later hits. Verify: AS3 tests for unchanged, edited first and middle calls, failed, never started, started-only and changed parallel slots. Compare actual request sets and the returned value to `chunk-dy1shxyf.js` `yKs`, `dn` and the started-hit branch.
- [ ] AC3 An edit outside the calls need not invalidate ordinary results. Only hidden-script runs require the original unedited file. Verify: AS4 tests edit a comment and a prompt separately, then repeat against a hidden-script digest. Check refusal before launch (`chunk-8d7sd4x9.js` hidden branch and `chunk-gwsjqgy4.js` hiddenScriptSha256).
- [ ] AC4 Add the tests and fixture members to R66 with ticket 54. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. The harness forwards only a Session id, cannot substitute a generated run id and permits no file edit between launches. The accepted id pattern is `^wf_[a-z0-9-]{6,}$` (`Vht`), distinct from how 43 generates ids. Use source-based Ryuzi replays for actual resume, including edited paths and busy states. Record these as unmeasured. Apply any available recording first.

## Scope

Owns: workflow-resume.
Touches shared: run registry and journal restore.
Out of scope: server handoff and restoring another Session's run.

## Open questions

None.
