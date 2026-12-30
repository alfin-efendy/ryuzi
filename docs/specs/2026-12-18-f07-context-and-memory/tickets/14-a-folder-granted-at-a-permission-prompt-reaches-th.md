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

After a permission prompt first adds a folder to the working directories, the next request ends with an environment update that names the folder, with its cache marker, and later requests carry it as a plain string. Demo path: grant a path outside the workspace at a prompt and read the next request.

## Why

The cache marker on the update and its plain-string form in later requests are compared by no test of the request on the wire. Spec: f07-context-and-memory R48.

## Interfaces

Consumes (exists at this ticket's base):
- The grant update builder `directories_added` in the engine's tool code, and the Anthropic adapter's placement of the cache marker on the request's last message (existing).
Produces (exact, because no other ticket builds on it):
- Nothing.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/authorization/grant-update-request-120x40.json`, when the shell grants a folder at the prompt of its third step (choice 2 for `mkdir m2`, which grants the working directory itself), then the request that carries the call's result ends with the messages of `expected.requestAfterChoice2.messagesAppended`: the `tool_use`, the `tool_result` without a cache marker, and a system-role update of one text block that carries the cache marker. Verify: a test at the shell seam compares the request with the fixture.
- [ ] AC2 Given the same fixture, when a later request is sent after the next prompt, then the update is a system-role message with a plain string and no marker, in the place where it was first sent, and the marker is on the new prompt's block. Verify: the same test.
- [ ] AC3 Given `tests/fixtures/authorization/grant-outside-and-repeat-120x40.json`, when a grant is repeated and when a folder comes from `--add-dir`, then the request after each carries no update. Verify: the same test.
- [ ] AC4 The ledger row of R48 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The update text is a short functional message that ADR 0048 keeps in the comparator's wording. The first and fourth steps of the fixture belong to auto mode, which Ryuzi does not offer (ADR 0025): the test answers those prompts with Ryuzi's own choices and compares only the messages that the fixture lists for the third step and the later request. The existing tests of the area stay as guards.

## Scope

Owns: context/environment-update.
Touches shared: none.
Out of scope: the prompt itself and the grant rules (F08, F09).

## Hints (may be stale)

It waits for 13 because both tickets own the area `context/environment-update` and add tests for the update. The adapter already puts the marker on the last message and sends a system message as a plain string otherwise, so the new test may pass without a change of code. The existing tests are `crates/ryuzi-engine/src/application/tools/turn_loop.rs::choice_two_for_a_path_outside_grants_its_folder` and `crates/ryuzi-engine/src/application/tools.rs::granting_the_primary_folder_announces_it_once`.

## Open questions

None.
