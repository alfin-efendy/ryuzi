---
id: f12-background-and-delegated-work/45
type: story
title: "Run a trusted workflow by name"
status: ready-for-agent
blocked_by: [43]
covers: [R66]
areas: [workflow-names]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: Run a trusted workflow by name

## Outcome

A named call picks the nearest valid definition. Demo path: put two definitions of the same name in the profile and Workspace and return different markers.

## Why

Local workflows and child scripts need one resolution order. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `Workflow` (from 43)
Produces (exact, because later tickets and the ledger build on it):
- `trusted workflow lookup by name and one level of inline child invocation`

## Acceptance criteria

- [ ] AC1 Scan the profile's workflows folder and eligible `.ryuzi/workflows` folders from the working directory upward, stopping before home and after the repository root (`chunk-e3zbgx9h.js`, `hse` and `Se`, `chunk-3ttvc3vm.js`, `H4n`, `chunk-yx01g0pp.js`, `ro` and `Je`). Read only immediate .js files with literal leading `export const meta`. Validate metadata at discovery and the body at launch. Nearest project wins over ancestors then user. Verify: AS3 cases with conflicting names, invalid headers, malformed bodies, a control character in the body (43 AC4), nested files, .mjs, .cjs and .ts (`chunk-bf3xwe2e.js` `E$r`, `chunk-e3zbgx9h.js` `hse`). Seed a repository with distinct root and parent markers in `prepare`. Add Git’s `cmd` directory to the case PATH through `env`. Repeat from a linked worktree with a main-checkout-only marker. Match inclusion or absence in lookup. `E$r` calls `hse` through `h`, which has no `N9r` main-checkout fallback. Check a home marker separately.
- [ ] AC2 Skip an untrusted outside project owner and exempt the profile. Match the warning and its three-impression limit. Verify: AS4 tests with trusted and untrusted ancestors using `domain/workspace.rs` TrustRoot and `application/workspace.rs`. Record a terminal case for the warning. Mark trust states unavailable in the trusted harness as source-only (`chunk-apeq4vjx.js` `Yid` and `chunk-7efwbsvy.js` `F9t`).
- [ ] AC3 Resolve valid custom definitions before plugin and built-in definitions (`chunk-00wsp1ym.js` `TBt` and `ljo`, `chunk-bf3xwe2e.js` `cjo`). Invoke by name or one level of `workflow(name,args)` and return the child value. A child cannot invoke another workflow. Its `phase()` does nothing (`chunk-dy1shxyf.js`, child realm `phase:bit(()=>{})`). Verify: AS3 marker returns for named, child, unknown name and over-depth cases and a child phase between two parent markers. Check that no child phase appears and the parent phase stays unchanged. Add unit tests with stub plugin and built-in definitions.
- [ ] AC4 Apply allow, ask and deny rules for `Workflow(<name>)` and compare the no-rule case. Check a mismatched name and inline script together. Verify: AS3 compare the selected script, `Workflow <name> blocked by permission rules`, available names on lookup failure, permission_denials and absence of work on refusal (`chunk-8d7sd4x9.js`, `z` and `checkPermissions`).
- [ ] AC5 Add the tests and fixture members to R66 with ticket 45. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print and terminal cases above separately. Seed files before launch in the comparator profile and .claude project folders. Use synthetic marker scripts and inspect requests, results and the 120×40 warning rows at AS2.

## Scope

Owns: workflow-names.
Touches shared: workflow lookup and Workspace trust reader.
Out of scope: plugin contributions (F10), path references (46) and bundled definitions (55).

## Open questions

None.
