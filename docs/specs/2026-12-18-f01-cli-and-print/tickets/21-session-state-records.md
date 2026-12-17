---
id: f01-cli-and-print/21
type: story
title: "Print writes the Session state records"
status: ready-for-agent
blocked_by: []
covers: [R37]
areas: [stream/session-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: Print writes the Session state records

## Outcome

Session state changes write `system/session_state_changed`, `session_title_changed`, `session_metadata`, `session_writes_lost`, `local_command`, `commands_changed`, `shell_cwd`, `start_folder`, `vcs_state_changed`, `checkpoint_done`, `rewind_stand_in`, `placed` and `dev_intent` records to the stream. Ryuzi writes `local_command` to the Session journal only today. Demo path: change the Session's title in a run and read the record on stdout.

## Why

No stream-json fixture records these records. Spec: f01-cli-and-print R37.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the thirteen situations, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written to stdout as a `system` record, for each of `session_state_changed`, `session_title_changed`, `session_metadata`, `session_writes_lost`, `local_command`, `commands_changed`, `shell_cwd`, `start_folder`, `vcs_state_changed`, `checkpoint_done`, `rewind_stand_in`, `placed`, `dev_intent`. Verify: a test per subtype at the executable seam compares its fixture.
- [ ] AC3 Given a local command, then the journal still holds its `local_command` entry as before. Verify: the existing journal test still passes.
- [ ] AC4 The ledger row of R37 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/session-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how a Session stores or changes its state, which belongs to F06.

## Open questions

None.
