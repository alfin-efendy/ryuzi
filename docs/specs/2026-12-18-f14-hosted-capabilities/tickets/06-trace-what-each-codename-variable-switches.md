---
id: f14-hosted-capabilities/06
type: task
title: "Trace what each codename variable switches"
status: ready-for-agent
blocked_by: []
covers: [SC1]
areas: [research/codename-variables]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Trace what each codename variable switches

## Outcome

Each of the 43 codename variables that R42 withdraws has a line that says what it switches in the code of 2.1.337, and the ones that switch something Ryuzi builds stand in the surface list of the family that builds it. Demo path: look up `CLAUDE_CODE_LANTERN_PRISM` in the surface lists and find it with `/skill-doctor`.

## Why

R42 withdraws the names `CLAUDE_CODE_<ADJECTIVE>_<NOUN>` as switches of the vendor's flag service. D10 of the spec leaves that basis in doubt: a variable that is set takes the place of the flag's value, so a user who sets one can turn a feature on. It asks for a trace, and no ticket held it. Spec: f14-hosted-capabilities SC1, D10.

Three are known: `CLAUDE_CODE_LANTERN_PRISM` turns `/skill-doctor` on (f10-extensions-and-hooks/24), `CLAUDE_CODE_NANKEEN_KESTREL` the Windows sandbox, which waits until after the first release (f08/R61, held by f08-actions-and-tools/25), and `CLAUDE_CODE_PEWTER_OWL` stands beside the switch of SendUserMessage (`chunk-g45mevvt.js`, f08-actions-and-tools/22). Four are gone from the strings of 2.1.358: `CLAUDE_CODE_AMBER_ASTROLABE`, `CLAUDE_CODE_BASALT_COVE`, `CLAUDE_CODE_CRYPTIC_HORIZON` and `CLAUDE_CODE_GORSE_PLOVER`.

## Interfaces

Consumes (exists at this ticket's base):
- The rows of R42 in `research/surface.md` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the codename variables of R42, then a table in a new section of `research/surface.md` of this family gives for each its flag, the chunk and the function that reads it, what a user would see change, and one of three results: text or request shape that Ryuzi words itself, a safety or repair switch with no visible effect, or a feature. Verify: a script counts 43 lines and finds each name in its chunk.
- [ ] AC2 Given a variable whose result is a feature that a family builds, then its row moves to that family's surface list and requirement, and the ticket that builds or holds the feature names it. Verify: `make docs-check` prints no failure, and each name stands in exactly one list.
- [ ] AC3 Given the four names that 2.1.358 lacks, then their rows say so. Verify: a search of the strings of 2.1.358 finds none of them.
- [ ] AC4 D10 of the spec names the result. Verify: the row is read, and `spec.mjs check` reports only the approval.

## Test seam

No test: reading and documents. The reference is searched and never run.

## Scope

Owns: research/codename-variables.
Touches shared: the surface lists of other families.
Out of scope: building a feature that the trace finds.

## Hints (may be stale)

`FE(name, model, data, variable)` in `chunk-8mwebe6s.js` and the pattern `r.CLAUDE_CODE_<X>??S("tengu_<x>",…)` show how a variable stands before its flag. Most of them steer a prompt text or a request and have no counterpart in Ryuzi.

## Open questions

None.
