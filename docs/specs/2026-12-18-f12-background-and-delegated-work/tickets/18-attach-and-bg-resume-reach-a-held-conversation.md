---
id: f12-background-and-delegated-work/18
type: story
title: "Attach a Client and hand off a background screen"
status: ready-for-agent
blocked_by: [17]
covers: [R44]
areas: [background-attach]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Attach a Client and hand off a background screen

## Outcome

Demo path: Attach during a Turn, detach with a draft, then resume control from another terminal.

## Why

A change of Client must preserve the sole writer. Spec: f12-background-and-delegated-work R44.

## Interfaces

Consumes (exists at this ticket's base):
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
- `a Client can list the service’s Sessions and stop one by short id` (from 17)
- `A launch request from a client to the service` (from 16)
Produces (exact, because later tickets and the ledger build on it):
- `A client can ask the service to attach it to a Session, to resize the Session's pseudo terminal, and to wake a stopped Session from its journal`

## Acceptance criteria

- [ ] AC1 Attach during the held Turn, resize to 120×40 and enter the alternate buffer. Release the reply and submit the second prompt. Compare redraw, modes, footer and journal continuity. Verify: AS2 conhost against `attach-120x40.json` launches[0], modeResend and footer with the ADR 0025 mode substitution. Use a seeded name before 21. Check name selection using `logs-piped.json` expected.byName and source `chunk-06334fgv.js` attach lookup.
- [ ] AC2 Detach with Ctrl+Z and close the console during a later Turn. Restore the terminal and leave the worker running to completion. Wake a stopped job with a new pid, the same history and no request. Verify: AS2 and AS4 against launches[0..2] inclusive and negativePaths for missing arguments and ids.
- [ ] AC3 Keep an unsubmitted draft across detach and reattachment without a new request. Check missing id in both launch forms. Verify: AS2 replay `attach-failed-and-draft-120x40.json` launches[0].steps and expected.checkpoints.
- [ ] AC4 When B attaches over A at a pending Write, A shows the recorded handoff and exits. Closing B and joining again preserves the question. Escape rejects it once. Verify: AS5 with two Ryuzi Clients against `attach-two-observers-120x40.json` launches[0].steps and launches[1].steps, expected.requests and expected.files. Check the journal lock never has two writers.
- [ ] AC5 Retain 18 on R44 and keep it partial for any missing F02 actions. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Reuse existing recordings only. Test concurrent Clients in Ryuzi.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-attach.
Touches shared: worker terminal control.
Out of scope: F02 bindings, the view hint (67) and resume copies (66).

## Open questions

None.
