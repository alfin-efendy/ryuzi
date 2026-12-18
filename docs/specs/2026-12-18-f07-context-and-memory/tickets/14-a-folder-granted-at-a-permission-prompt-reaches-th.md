---
id: f07-context-and-memory/14
type: story
title: "A folder granted at a permission prompt reaches the next request"
status: ready-for-agent
blocked_by: [13]
covers: [R48]
areas: [context/environment-update]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: A folder granted at a permission prompt reaches the next request

## Outcome

After a permission prompt first adds a folder to the working directories, the next request ends with an environment update that names the folder, with its cache marker, and later requests carry it as a plain string. Demo path: grant a path outside the workspace and read the next request.

## Why

The cache marker on the update and its plain-string form in later requests are compared by no test of the request on the wire. Spec: f07-context-and-memory R48.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The environment update builder and its marker form (from 13)
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/authorization/grant-update-request-120x40.json`, when the recorded grant is made at the permission prompt, then the next request ends with the update, its marker as recorded. Verify: a test at the shell seam compares the request with the fixture.
- [ ] AC2 Given the same fixture, when later requests are sent, then the update is a plain string in them, as recorded. Verify: the same test.
- [ ] AC3 The ledger row of R48 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: context/environment-update.
Touches shared: none.
Out of scope: the prompt itself and the grant rules (F08, F09).

## Hints (may be stale)

The existing tests are `crates/ryuzi-engine/src/application/tools/turn_loop.rs::choice_two_for_a_path_outside_grants_its_folder` and `crates/ryuzi-engine/src/application/tools.rs::granting_the_primary_folder_announces_it_once`.

## Open questions

None.
