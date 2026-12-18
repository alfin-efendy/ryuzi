---
id: f12-background-and-delegated-work/32
type: story
title: "/workflows browses the running and completed workflows"
status: ready-for-agent
blocked_by: [30]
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
- `a workflow run` (from 30), whose launch answers `async_launched` with a `runId`.
- `the workflow run list` (from 30), which lists each run with its `runId`, its title and its state.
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

The family spec's Testing decisions: an AS2 test on conhost, which compares the screen. Screen text is compared row by row after the identity substitution of ADR 0003. The panel's rows are not prose sent to the Provider, so ADR 0025's rule does not apply to them.

## Edge cases to pin

- A run that was resumed with `resumeFromRunId` is listed once, under its run id.

## Scope

Owns: workflow-browser, and the state and proof of the ledger row of R71.
Touches shared: the shell's command table (one entry gains behaviour).
Out of scope: the Workflow tool (30), hiding `/workflows` when workflows are off (31), the approval prompt that a Workflow call raises in the shell, and the `/__remote-workflow` command (F14). The recording avoids the prompt with an allow rule for the Workflow tool in the working folder's local settings.

## Hints (may be stale)

- The reference's command is `chunk-z1v0c16v.js`: `type:"local-jsx"`, `immediate:!0`, enabled by the same gate as the Workflow tool. The panel's own module is not cited there.
- Record only through the measurement harness (a terminal, on loopback; its rules are in its `TASK-HEADER.md`). Hold a reply with `b2.held` to keep a run running while the screen is read.
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
