---
id: f12-background-and-delegated-work/142
type: story
title: "Deep research handles overlapping searches and mixed claims as recorded"
status: ready-for-agent
blocked_by: []
covers: [R79]
areas: [workflow/deep-research-cases]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 142: Deep research handles overlapping searches and mixed claims as recorded

## Outcome

`/deep-research` gives the recorded phases and result also when searches find the same pages, when more claims come back than it checks, and when some claims are refuted and others stay open. Demo path: run it against the mock Provider with the answers of such a case and compare the result.

## Why

`tests/fixtures/background/deep-research-print.json` records the usual run. Ryuzi follows the source for the rest, and its tests repeat what was read: hosts and titles that need quoting in a label, searches that overlap, more than 25 claims of mixed importance and quality, and a run with refuted and unverified claims together. Spec: f12-background-and-delegated-work R79.

## Interfaces

Consumes (exists at this ticket's base):
- The bundled workflow `deep-research` and its tests (existing, ticket 55), and the mock Provider, which answers the searches and the fetches.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run in print mode under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the mock answering every request, when two searches return three pages in common, when a page's title holds a quote, a line end, a bracket and 300 characters and its host is an IP address with a port, when 40 claims come back with each importance and each quality, when one claim is refuted, one stays unverified and one is confirmed, and when every claim is refuted, then the calls with their labels, the schemas, the number of fetches and checks, the logs and the result are recorded. Verify: the new fixture tests/fixtures/background/deep-research-rare-print.json exists and names 2.1.358.
- [ ] AC2 Given the overlapping searches, then a page is fetched once, and the labels equal the recording. Verify: a test compares the calls.
- [ ] AC3 Given 40 claims, then the same claims are checked, in the recorded order and number. Verify: a test compares the agents' prompts by the claim that each holds.
- [ ] AC4 Given refuted and unverified claims, then the result names each in its recorded part, and a run whose claims are all refuted ends as recorded. Verify: a test compares the members of the result. Its words are Ryuzi's own (ADR 0025, ADR 0079).
- [ ] AC5 The ledger row of R79 names the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. The switches of the bundled skills stay f10-extensions-and-hooks/25's. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS3 of the root spec: a print run against the mock Provider, seen through the requests of the workflow's agents and the result.

## Edge cases to pin

- Real searches, real pages and a live Model are not recorded. Nothing offline can show them, and the row does not ask for it.
- Where the recording differs from the source that Ryuzi follows, the recording wins.

## Scope

Owns: workflow/deep-research-cases.
Touches shared: none.
Out of scope: the switches that take the command away (f10-extensions-and-hooks/25), an organization's list of allowed skills (product-parity/D10), and WebSearch and WebFetch themselves (F08).

## Open questions

None.
