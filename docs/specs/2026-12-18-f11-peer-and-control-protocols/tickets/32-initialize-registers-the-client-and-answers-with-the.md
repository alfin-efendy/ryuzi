---
id: f11-peer-and-control-protocols/32
type: story
title: "initialize registers the client and answers with the Session's facts"
status: ready-for-agent
blocked_by: [02]
covers: [R41]
areas: [control/initialize]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: initialize registers the client and answers with the Session's facts

## Outcome

`initialize` registers the client's hooks, SDK servers, agents and output schema and answers with the commands, Models and account; `--await-initialize` and `--initialize-fields` read it at start-up. Demo path: write an `initialize` request and read the reply.

## Why

There is no `initialize`; `--await-initialize` and `--initialize-fields` are not measured. Spec: f11-peer-and-control-protocols R41.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- The registered client state of `initialize`: its hooks, SDK servers, agents and output schema, readable by later control tickets.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `initialize` with each of its fields, and `--await-initialize` and `--initialize-fields` at start-up is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an `initialize` request, then the reply lists the commands, Models and account as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `--await-initialize`, then the run waits for the request before the first Turn. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given `--initialize-fields`, then the start-up reads the fields as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R41 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/initialize.
Touches shared: none.
Out of scope: what a registered hook does when called (the ticket of R44) and the servers a client hosts (R47).

## Open questions

None.
