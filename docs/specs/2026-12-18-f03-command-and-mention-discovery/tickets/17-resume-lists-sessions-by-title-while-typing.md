---
id: f03-command-and-mention-discovery/17
type: story
title: "/resume with a text lists the Sessions whose title matches"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [discovery/resume-titles]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: /resume with a text lists the Sessions whose title matches

## Outcome

While `/resume <text>` is typed, the composer lists up to ten Sessions whose title holds the text, and Enter on one opens it. Demo path: name a Session `release notes`, start the shell, type `/resume rel`, press Enter and the Session is open.

## Why

Ryuzi draws the argument hint and nothing else, so the user needs the picker or the ID. The reference searches the titles with `limit:10` and lists them as suggestions of the type `custom-title` (chunk-7efwbsvy.js: `Ei.commandName==="resume"`, `id:"resume-title-..."`). Spec: f03-command-and-mention-discovery R30.

## Interfaces

Consumes (exists at this ticket's base):
- The Session list with its titles that `/resume` opens, and the argument rows of the composer (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with twelve seeded Sessions of which eleven have a title that holds `probe`, when `/resume `, `/resume p`, `/resume probe`, `/resume PROBE 1` and `/resume nosuch` are typed and a row is chosen with Down and Enter, with Tab and with Esc, then the rows, their descriptions, the order, the draft and the Session that opens are recorded. Verify: the new fixture tests/fixtures/discovery/resume-titles-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each step, then the rows and what the keys do equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 The reading of the titles holds up no key, and the rows of a query that is no longer typed are never shown. Verify: a test at the adapter seam with a list that answers late.
- [ ] AC4 Given `/resume <Session ID>` and `/resume <text>` with no row chosen, then Enter does what it does today. Verify: the existing tests pass.
- [ ] AC5 The ledger row of R30 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: discovery/resume-titles.
Touches shared: the Session list of F06, read only.
Out of scope: the picker that `/resume` opens, and what `/resume <text>` does on Enter without a row (f06-sessions-and-history/25).

## Open questions

None.
