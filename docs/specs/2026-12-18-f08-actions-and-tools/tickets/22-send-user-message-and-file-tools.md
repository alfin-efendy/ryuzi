---
id: f08-actions-and-tools/22
type: story
title: "SendUserMessage and SendUserFile deliver in brief mode"
status: ready-for-agent
blocked_by: []
covers: [R52]
areas: [tools/send-user]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: SendUserMessage and SendUserFile deliver in brief mode

## Outcome

The SendUserMessage and SendUserFile tools send the user a message or files where `--brief`, `CLAUDE_CODE_BRIEF`, `CLAUDE_CODE_PEWTER_OWL_TOOL` and `CLAUDE_CODE_ATTACHMENTS_BY_PATH` allow, and in brief mode a Turn ends only after SendUserMessage delivered the reply unless `DISABLE_BRIEF_MODE_STOP_HOOK` is set. Demo path: run a brief print run and compare the offer, the calls and the end of the Turn with the recordings.

## Why

Nothing records either tool or their gates, and Ryuzi has neither. Spec: f08-actions-and-tools R52.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's SendUserMessage and SendUserFile, their gates, the brief mode stop check and `DISABLE_BRIEF_MODE_STOP_HOOK` is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each combination of the gates, then each tool is offered or not as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given brief mode and a reply that did not go through SendUserMessage, then the Turn does not end and the request that follows equals the recording; given `DISABLE_BRIEF_MODE_STOP_HOOK`, then it ends. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 Given a call of each tool, then the result and the delivery equal the recordings. Verify: a test at the print seam compares the fixtures and observes the files.
- [ ] AC5 The ledger row of R52 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/send-user.
Touches shared: none.
Out of scope: the `--brief` option itself (F01).

## Open questions

None.
