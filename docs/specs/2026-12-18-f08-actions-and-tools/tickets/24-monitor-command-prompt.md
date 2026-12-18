---
id: f08-actions-and-tools/24
type: story
title: "The Monitor command prompt matches its recording"
status: draft
blocked_by: []
covers: [R54]
areas: [permission/monitor-prompt]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The Monitor command prompt matches its recording

## Outcome

The permission prompt of the Monitor tool, in the shell, shows the command to watch as a "Monitor command" and runs, refuses or saves as chosen. Demo path: call Monitor in the shell with a command that needs approval and compare the prompt with the recording.

## Why

`tests/fixtures/background/bg-monitor-tty-120x40.json` records the Monitor tool without its prompt, and nothing records the prompt. Ryuzi has the Monitor tool in print mode (`crates/ryuzi-engine/src/application/tools/monitor.rs`) and none in the shell. The shell's Monitor tool is built by f12-background-and-delegated-work/12, and the prompt cannot be drawn before it. Spec: f08-actions-and-tools R54.

## Interfaces

Consumes (exists at this ticket's base):
- The Monitor tool in the shell (from f12-background-and-delegated-work/12, another spec's ticket that this ticket waits for).
- The Monitor tool in print mode (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's "Monitor command" prompt and its choices are recorded as fixtures, from the reference build 2.1.337, run only through the stock measuring harness (a terminal at 120x40 on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The recording holds the prompt as drawn, each choice, the refusal, and the saved rule. The choice that runs the command needs a shell, which cannot start inside the harness sandbox, so that case is recorded outside it, as `TASK-HEADER.md` describes. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the Monitor tool in the shell and a call whose command needs approval, then the prompt, the run, the refusal and the saved rule equal the recording. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 The ledger row of R54 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: permission/monitor-prompt.
Touches shared: none.
Out of scope: the Monitor tool itself, and its WebSocket form with its own prompt (F12).

## Hints (may be stale)

The reference's permission check of the Monitor tool is in `chunk-pttehbb1.js` (`checkPermissions`: a command goes through the shell permission check, a WebSocket through `Monitor websocket`). The spec's evidence quote for R54 in `chunk-7efwbsvy.js` is a plugin error text and does not hold the prompt's title, so the recording settles the title. The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files.

## Open questions

- This ticket waits for f12-background-and-delegated-work/12, which builds the Monitor tool in the shell. It becomes `ready-for-agent` when that ticket is done. A ticket of another spec cannot be a `blocked_by` edge here.
