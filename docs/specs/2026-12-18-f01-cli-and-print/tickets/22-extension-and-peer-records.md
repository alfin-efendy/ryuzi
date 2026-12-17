---
id: f01-cli-and-print/22
type: story
title: "Print writes the extension and peer records"
status: ready-for-agent
blocked_by: []
covers: [R38]
areas: [stream/extension-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Print writes the extension and peer records

## Outcome

Extensions and peers write `system/elicitation_complete`, `control_request_progress`, `plugin_install`, `scheduled_task_fire`, `peer_message_hold`, `tool_host_result` and the plugin UI records `ui_*` to the stream. Demo path: finish an elicitation in a run and read the record.

## Why

No fixture records these records, and Ryuzi writes none. Spec: f01-cli-and-print R38.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the six situations and each `ui_*` subtype the reference writes, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written as a `system` record, for each of `elicitation_complete`, `control_request_progress`, `plugin_install`, `scheduled_task_fire`, `peer_message_hold`, `tool_host_result`, `ui_*`. Verify: a test per subtype at the executable seam compares its fixture. For `ui_*`, the test covers each subtype that the recording holds.
- [ ] AC3 The ledger row of R38 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/extension-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how extensions and peers work, which belongs to F10 and F11.

## Open questions

None.
