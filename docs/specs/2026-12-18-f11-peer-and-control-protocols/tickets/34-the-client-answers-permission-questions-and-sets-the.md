---
id: f11-peer-and-control-protocols/34
type: story
title: "The client answers permission questions and sets the permission mode"
status: ready-for-agent
blocked_by: [02]
covers: [R43]
areas: [control/permissions]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The client answers permission questions and sets the permission mode

## Outcome

The client answers `can_use_tool`, sets the permission mode, lists the live rules and overrides a server's tool permissions; a reply with an unknown `request_id` is ignored. Demo path: run with `--permission-prompt-tool stdio`, let the Model ask for a Write and answer it.

## Why

There is no `can_use_tool` or `set_permission_mode`; `list_permission_rules` and the server override are not measured. Spec: f11-peer-and-control-protocols R43.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `--permission-prompt-tool stdio` and a Write, then the client receives `can_use_tool`, and the right reply decides the Action, as `tests/fixtures/protocols/stream-json-control-requests.json` records. Verify: a test at AS1 compares the fixture.
- [ ] AC2 Given a reply with an unknown `request_id`, then nothing changes. Verify: a test at AS1.
- [ ] AC3 Given `set_permission_mode`, then the mode changes as recorded and an unknown mode is refused. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The reference's behaviour for `list_permission_rules` and the override of a server's tool permissions is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC5 Given those two requests, then the replies equal the new recording and no grant comes without a decision. Verify: a test at AS1 compares the fixture.
- [ ] AC6 The ledger row of R43 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/permissions.
Touches shared: none.
Out of scope: `--permission-prompt-tool` parsing and the prompts (F08) and the permission rules (F09).

## Open questions

None.
