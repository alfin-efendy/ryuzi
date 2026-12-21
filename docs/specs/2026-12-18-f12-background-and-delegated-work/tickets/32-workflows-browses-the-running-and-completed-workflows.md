---
id: f12-background-and-delegated-work/32
type: story
title: "/workflows browses the running and completed workflows"
status: ready-for-agent
blocked_by: [43, 53, 54]
covers: [R71]
areas: [workflow-browser]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: /workflows browses the running and completed workflows

## Outcome

In the shell, `/workflows` opens a panel that lists the Session's workflow runs, the running ones and the completed ones. Demo path: start a workflow, type `/workflows` while it runs and see it listed as running, wait for its end and open the panel again to see it listed as completed.

## Why

The open work of R71. Spec: f12-background-and-delegated-work R71.

## Interfaces

Consumes (exists at this ticket's base):
- `a workflow run` (from 43), whose launch answers `async_launched` with a `runId`.
- `the workflow run list` (from 43), which lists each run with its `runId`, its title and its state.
- `the shell offers Workflow and presents its approval and completion` (from 53)
- `same-Session resume with one list entry per run id` (from 54)
- `/workflows` as a name in the slash-command list (existing, `apps/cli/tests/terminal_discovery.rs`).
Produces (exact, because the ledger builds on it):
- `/workflows`: an immediate command that opens the panel of the Session's workflow runs.

## Acceptance criteria

- [ ] AC1 Given the shell and no workflow run, when `/workflows` is entered, then the panel shows the recorded empty state, and the key that the recording closes it with returns to the composer. Verify: an AS2 test on conhost (ADR 0001), which compares the screen after each step against a new recording of the reference under `tests/fixtures/background/`.
- [ ] AC2 Given a workflow run that has not ended (the recording holds the reply of the run's last agent), when `/workflows` is entered, then the panel lists the run as running, with the rows the recording shows (at least its title from the script's `meta` block and its state). Verify: an AS2 test on conhost against the same recording as AC1.
- [ ] AC3 Given the same run after its end, when `/workflows` is entered, then the panel lists the run as completed, as the recording shows it, and a run that failed is listed as the recording shows a failed run. Verify: an AS2 test on conhost against the same recording as AC1.
- [ ] AC4 Given a Turn that is still running, when `/workflows` is entered, then the panel opens at once, without waiting for the Turn to end (the reference marks the command immediate). Verify: an AS2 test on conhost against the same recording as AC1.
- [ ] AC5 The ledger row of R71 names its new proof and carries the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Hold the last agent and the active Turn separately with `b2.held`. Use an allow rule for Workflow. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

The family spec's Testing decisions: an AS2 test on conhost, which compares the screen. Screen text is compared row by row after the identity substitution of ADR 0003. The panel's rows are not prose sent to the Provider, so ADR 0025's rule does not apply to them.

## Edge cases to pin

- Test a resumed run at AS2 with 54's generated run id. The list shows one entry for the id. The harness cannot supply that id. Mark this case as read from source and unmeasured in R71's partial gap along with any missing F02 action.

## Scope

Owns: workflow-browser, and the state and proof of the ledger row of R71.
Touches shared: the shell's command table (one entry gains behaviour).
Out of scope: the Workflow tool (43), hiding `/workflows` when workflows are off (31), the approval prompt that a Workflow call raises in the shell, and the `/__remote-workflow` command (F14). The recording avoids the prompt with an allow rule for the Workflow tool in the working folder's local settings.

## Hints (may be stale)

- The reference's command is `chunk-z1v0c16v.js`: `type:"local-jsx"`, `immediate:!0`, enabled by the same gate as the Workflow tool. The panel's own module is not cited there.
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
