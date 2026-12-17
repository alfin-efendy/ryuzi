---
id: f11-peer-and-control-protocols/39
type: story
title: "The client reads and writes settings over the control protocol"
status: ready-for-agent
blocked_by: [02]
covers: [R48]
areas: [control/settings]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: The client reads and writes settings over the control protocol

## Outcome

The client reads the effective and per-source settings, applies flag settings, and writes the local or user settings file over the control protocol. Demo path: write the settings request and read the reply.

## Why

Nothing records the settings requests. Spec: f11-peer-and-control-protocols R48.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the settings read request, `apply_flag_settings` and the write requests for the local and user files is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a read request, then the reply holds the effective and per-source settings as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `apply_flag_settings`, then the flag settings apply to the run. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given a write request, then the file changes as recorded and an invalid key is refused. Verify: a test at AS1 reads the profile after the run.
- [ ] AC5 The ledger row of R48 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/settings.
Touches shared: none.
Out of scope: the settings keys and their sources (F09).

## Open questions

None.
