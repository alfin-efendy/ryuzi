---
id: f12-background-and-delegated-work/21
type: story
title: "The disable switch and the launch requests of a background Session"
status: ready-for-agent
blocked_by: [16]
covers: [R52, R55]
areas: [background-launch-requests]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The disable switch and the launch requests of a background Session

## Outcome

R52, R55 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: set disableAgentView and run --bg, then run --bg and read the title, classification and label requests.

## Why

The open work of R52, R55. Spec: f12-background-and-delegated-work R52, R55.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R52, R55 name (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R52, R55 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R52 holds in Ryuzi: The `disableAgentView` setting and `CLAUDE_CODE_DISABLE_AGENT_VIEW` turn off the agent view, `--bg`, `/background` and the background service. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/bg-launch-piped.json`.
- [ ] AC2 R55 holds in Ryuzi: A background launch sends the recorded title, state classification and label requests, whose label names the Session; `CLAUDE_CODE_BG_CLASSIFIER_MODEL` chooses the classifier's Model. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/bg-launch-piped.json`.
- [ ] AC3 The ledger rows of R52, R55 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: background-launch-requests, and the state and proof of the ledger rows of R52, R55.
Touches shared: none.
Out of scope: the service itself (16).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-launch-piped.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
