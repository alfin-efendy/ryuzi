---
id: f08-actions-and-tools/24
type: story
title: "The Monitor command prompt matches its recording"
status: ready-for-agent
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

The permission prompt of the Monitor tool, in the shell, shows the command to watch and runs, refuses or saves as chosen. Demo path: call Monitor in the shell with a command that needs approval and compare the prompt with the recording.

## Why

The shell offers the Monitor tool (f12-background-and-delegated-work/12, done), and where the decision of its command asks, it asks with the shell's own permission prompt, "whose form for Monitor is not measured" (ADR 0092). `tests/fixtures/background/bg-monitor-tty-120x40.json` records the tool without a prompt, and nothing else records one. Spec: f08-actions-and-tools R54.

The words "Monitor command" of R54 are not the prompt's title by the source: in 2.1.337 they occur once, in an error about a plugin's monitors (`chunk-7efwbsvy.js`). The recording settles the title.

## Interfaces

Consumes (exists at this ticket's base):
- The Monitor tool in the shell, its permission check as a Bash command's, and the shell's permission prompt (existing, ADR 0092, ADR 0070).
- The Monitor tool in print mode (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's permission prompt for a Monitor command and its choices are recorded as fixtures, from the reference build 2.1.358, run only through the stock measuring harness (a terminal at 120x40 on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The recording holds the prompt as drawn, each choice, the refusal, and the saved rule. The choice that runs the command needs a shell, which cannot start inside the harness sandbox, so that case is recorded outside it, as `TASK-HEADER.md` describes. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the Monitor tool in the shell and a call whose command needs approval, then the prompt, the run, the refusal and the saved rule equal the recording. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 The ledger row of R54 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: permission/monitor-prompt.
Touches shared: none.
Out of scope: the Monitor tool itself, and its WebSocket form with its own prompt (F12).

## Hints (may be stale)

The reference's permission check of the Monitor tool is in `chunk-pttehbb1.js` (`checkPermissions`: a command goes through the shell permission check, a WebSocket through `Monitor websocket`). The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files.

## Open questions

None.
