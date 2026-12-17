---
id: f03-command-and-mention-discovery/14
type: story
title: "An approved tool server's resources are listed and inserted in the @ list"
status: ready-for-agent
blocked_by: [11]
covers: [R26]
areas: [discovery/mcp-resource-mentions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: An approved tool server's resources are listed and inserted in the @ list

## Outcome

An approved tool server's resources appear in the @ list as `◇ <server>:<uri>`, its resource templates at the first `@`, a chosen one is inserted as `@<server>:<uri> `, and nothing is read before submit. Demo path: connect the mock tool server and compare the list with `tests/fixtures/discovery/agent-and-resource-mentions-120x40.json`.

## Why

Row R26 is measured, and Ryuzi lists no tool server resource in the @ list. Spec: f03-command-and-mention-discovery R26, and R24 for the inserted form.

## Interfaces

Consumes (exists at this ticket's base):
- The @ list's insertion forms and keys (from 11).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/agent-and-resource-mentions-120x40.json` and a mock tool server with resources, when `@` is typed, then the resource and template rows equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given a resource row is chosen, then the draft holds `@<server>:<uri>` and one space. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the list is open, then the mock tool server records no `resources/read` call before submit. Verify: a test at the terminal seam reads the server's call log.
- [ ] AC4 The ledger row of R26 has the state `delivered` with the new tests as proof and no gap, and the gap of R24 about resources is gone. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/mcp-resource-mentions.
Touches shared: the mention list rows (one source).
Out of scope: reading a resource on submit (F07, F11).

## Hints (may be stale)

The reference builds the row in chunk-7efwbsvy.js.

## Open questions

None.
