---
id: docs-restructure-parity-audit/01
type: story
title: "Write the root spec product-parity and get the owner's approval"
status: ready-for-agent
blocked_by: []
covers: [R2, R16, R17]
areas: [root-spec]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 01: Write the root spec product-parity and get the owner's approval

## Outcome

`docs/specs/<date>-product-parity/spec.md` holds the rules that every family follows, and the owner has approved it. Demo path: an agent reads only the root spec and states, for a reference item it has not seen, which family owns it, how its requirement row and surface row are written, and which scope value applies.

## Why

Every family spec, the check command and the cleanup depend on these rules. Spec: docs-restructure-parity-audit R2, R16, R17, Design "The root spec" and the rows of "What each old document becomes" that name the root spec.

## Interfaces

Consumes (exists at this ticket's base):
- The old whole-product spec at `D:\Documents\repo\project\ryuzi\.scratch\full-product\spec.md` (existing, untracked, in the main checkout).
- `docs/plans/001-product-design.md`, `docs/plans/README.md` and `docs/plans/roadmap.md` (existing).
- The extraction method of the survey, `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\01-ref-method.md` (existing, uncommitted).
Produces (exact, because 03, 04, 06 and 07 to 21 build on it):
- `docs/specs/<date>-product-parity/`: the root folder, dated on the day this ticket runs.
- `| <item> | <kind> | <reference evidence> | <requirement> |`: the surface row, with a kind of the Binding constraints and the requirement as `R<n>`.
- `| <path> | <text or —> | <reason> |`: the allowlist row, under the heading `### Allowlist` in the root spec's Design. A `—` allows the whole file or folder.
- The extraction method, the family order and the six renamed acceptance seams, in the root spec.

## Acceptance criteria

- [ ] AC1 `spec.mjs check` reports no error on the root spec, and `spec.mjs approve` has recorded the owner's name and the digest after the owner's yes to the file. Verify: `spec.mjs check` and the `approved` line.
- [ ] AC2 The root spec holds each item that R2 lists. Verify: review against R2's list.
- [ ] AC3 Its decision log holds the first-release scope baseline of 2026-12-16 (D6), the host phase rule (D5), and each scope ruling that a `not-copied` or `deferred` row will cite. Verify: review.
- [ ] AC4 The allowlist holds this spec's folder, every string literal in a `.rs` file, and every fixture value that a test reads or that records the reference's traffic, wherever the old-id pattern matches at this ticket's base. Verify: the old-id search over `src/`, `tests/`, `tools/` and `fixtures/`, with the allowlist applied, leaves only comments, documents and fixture prose fields.
- [ ] AC5 The content of each old document that the design table gives to the root spec is in it: the old spec's stories and seams, the product design, the README's decisions and the roadmap. Each decision that passes the three-test triage of `decision-records.md` is named as an ADR candidate for 42. Verify: review against the headings of each source.
- [ ] AC6 The root spec states the ledger update rule of R16. Verify: review.

## Test seam

No test: a spec document, verified by `spec.mjs check` and the owner's review.

## Scope

Owns: root-spec.
Touches shared: none.
Out of scope: the family specs (07 to 21), the real `index.md` (43), writing new ADRs (42), allowlist entries for documents, whose old ids 40 replaces.

## Hints (may be stale)

- Spec format: `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\brainstorming\references\spec-format.md`. ADR triage: `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\brainstorming\references\decision-records.md`.
- The survey's notes: `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\` (`ref-*.md` for the reference, `chk-*.md` for the old checklists, `fmt-*.md` for the old documents).
- The reference modules are minified chunks under `D:\Documents\repo\reference\claude-code-2.1.337\modules\`. Search them with bounded patterns and never run the reference binary.

## Open questions

None.
