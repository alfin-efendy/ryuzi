---
id: f12-background-and-delegated-work/55
type: story
title: "Run the bundled deep-research workflow by name"
status: ready-for-agent
blocked_by: [45, 51, 53]
covers: [R79]
areas: [deep-research]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 55: Run the bundled deep-research workflow by name

## Outcome

A user submits `/deep-research <question>` and receives findings with citations. Demo path: script a duplicate URL and a refuted claim and inspect the report.

## Why

This is the bundled workflow registered in the reference. Spec: f12-background-and-delegated-work R79.

## Interfaces

Consumes (exists at this ticket's base):
- WebSearch through the search service of ADR 0057 and WebFetch in `application/tools/web_fetch.rs` (existing).
- `trusted workflow lookup by name and one level of inline child invocation` (from 45)
- `workflow schema calls return validated objects or null` (from 51)
- `the shell offers Workflow and presents its approval and completion` (from 53)
Produces (exact, because later tickets and the ledger build on it):
- `the bundled deep-research command and its cited Workflow result`

## Acceptance criteria

- [ ] AC1 Register only deep-research (`chunk-5zsab5k8.js`, `initBundledWorkflows`). Pass the trimmed question to Workflow as args with that name. At default settings the command is user-invocable and excluded from autonomous Model command selection. Verify: AS2 replay the slash menu and submission. Compare `tests/fixtures/discovery/slash-menu-120x40.json` `menu.entries`, the resulting request and a Model command attempt. Test a direct named Workflow call separately under permission rules (`chunk-5zsab5k8.js` `i`, `N6l`, `chunk-g2z69syr.js` `m` and `chunk-8d7sd4x9.js` `z`).
- [ ] AC2 Respect the bundled-skills switch and allowlist where available. A valid custom workflow of the same name wins. Verify: AS3 print recordings with a custom marker, invalid override, `disableBundledSkills` and `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS`. Use `RYUZI_DISABLE_BUNDLED_SKILLS` in Ryuzi. Test policy filtering from source (`chunk-rrf8608y.js` `fjo` and `chunk-d993y2z4.js` `Cne`, `mge`). Name any missing F09 policy or F10 contribution support in the gap.
- [ ] AC3 Write an original script and prompts. Split the question into five angles, start five WebSearch agents concurrently, deduplicate URLs, fetch up to 15 sources via WebFetch and extract claims. Rank candidates and verify at most 25. Verify: AS3 mock the scope and search responses. Test full fan-out, duplicate URLs, limits, empty question, failed stage and unavailable web tools with synthetic results (`chunk-5zsab5k8.js` phases, MAX_FETCH and MAX_VERIFY_CLAIMS).
- [ ] AC4 Seek three adversarial votes per claim. Two refutations reject it. Fewer than two valid votes leave it unverified. Synthesize surviving findings with confidence, sources, summary and caveats. Verify: replay controlled votes, missing votes and synthesis failure. Check the report schema, citations and ordering against `chunk-5zsab5k8.js` survives and REPORT_SCHEMA. Assert each stage's purpose, required evidence and output shape in the prompts.
- [ ] AC5 Add the tests and fixture members to R79 with ticket 55. Keep a partial gap for unmeasured steps or missing family support. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the terminal and print cases above separately. Use the harness for invocation, tool availability and a short run with empty search results. Keep all web effects synthetic. Exercise the full script with local search and fetch doubles and controlled schema answers. Mark stages needing real web access or adaptive replies as source-only.

## Scope

Owns: deep-research.
Touches shared: bundled workflow registry and slash-command discovery.
Out of scope: external searches, policy implementation and F10 plugin loading.

## Open questions

None.
