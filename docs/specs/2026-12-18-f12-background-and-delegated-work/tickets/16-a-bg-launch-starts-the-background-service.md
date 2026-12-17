---
id: f12-background-and-delegated-work/16
type: story
title: "A --bg launch starts the background service"
status: ready-for-agent
blocked_by: []
covers: [R39, R40]
areas: [background-service]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: A --bg launch starts the background service

## Outcome

R39, R40 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run --bg with a prompt in a temporary profile and read backgrounded and the four hint lines.

## Why

The open work of R39, R40. Spec: f12-background-and-delegated-work R39, R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R39, R40 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R39, R40 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R39 holds in Ryuzi: `--bg "<prompt>"` starts the Session in the background and prints `backgrounded · <short id>` and the four hint lines, exit 0, before the first request; `--bg -p` conflicts, an untrusted Workspace is refused, and `--bg` without a prompt starts an idle Session. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/bg-launch-piped.json; tests/fixtures/background/bg-start-1-print.json`.
- [ ] AC2 R40 holds in Ryuzi: The first background launch starts a background service that owns the background Sessions, keeps its lock and log in the profile, restarts a Session whose process died, and exits after the last Session settled; `daemonColdStart` and `CLAUDE_CODE_DAEMON_COLD_START` choose a transient or an installed service. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/bg-launch-piped.json`.
- [ ] AC3 The ledger rows of R39, R40 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: background-service, and the state and proof of the ledger rows of R39, R40.
Touches shared: none.
Out of scope: agents, logs, attach and the other commands (17 to 21).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-launch-piped.json; tests/fixtures/background/bg-start-1-print.json`, `tests/fixtures/background/bg-launch-piped.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
