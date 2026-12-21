---
id: f12-background-and-delegated-work/46
type: story
title: "Persist workflow scripts and run a readable scriptPath"
status: ready-for-agent
blocked_by: [43, 45]
covers: [R66]
areas: [workflow-paths]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 46: Persist workflow scripts and run a readable scriptPath

## Outcome

The caller can edit and reuse a stored script. Demo path: read the launch path and run the file again.

## Why

An approved file and its executed contents must agree. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `a workflow run` (from 43)
- `trusted workflow lookup by name and one level of inline child invocation` (from 45)
Produces (exact, because later tickets and the ledger build on it):
- `permission-checked scriptPath reads and Session script persistence`

## Acceptance criteria

- [ ] AC1 Persist local scripts under the Session's `workflows/scripts/<slug>-<runId>.js`. Match which path the launch reports for inline, named and file calls. Verify: AS4 compare file bytes, slug, returned path and run identity with the captured profile and launch results (`chunk-xs8qwraz.js`, `zAe`, `gcs`).
- [ ] AC2 Accept a readable regular file with a single hard link up to 524288 bytes. Check the resolved file and permission, including when name, script or both accompany scriptPath. Refuse an inaccessible or changed target without launching unreviewed code. Verify: AS3 and AS4 cases for a relative and absolute path, conflicts, denied reads, missing file, directory, extra hard link, control characters in path and body and both sides of the size boundary. Check against `chunk-b9n4x7ks.js` `oen`, `chunk-8d7sd4x9.js` `z`, `checkPermissions`.
- [ ] AC3 Apply path checks to `workflow({scriptPath},args)`. Verify: record success and refusal for prepared files. In AS4 tests pass a previously returned path, then edit and retry. Compare result and new path with the persistence and lookup rules. Mark runtime path reuse and a file changed during review as source-only since the harness cannot insert that path or intervene between launches.
- [ ] AC4 Add the tests and fixture members to R66 with ticket 46. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Prepare small scripts with unique return markers. Check the profile copy after exit and compare the facts on where to edit and how to relaunch.

## Scope

Owns: workflow-paths.
Touches shared: Session storage and Workflow input selection.
Out of scope: resume, remote files and server-only name restrictions.

## Open questions

None.
