---
title: "Rewrite the project documentation into specs, ledgers and tickets traced to the reference"
spec_id: docs-restructure-parity-audit
status: in-progress
size: standard
created: 2026-12-17
approved: "2026-12-17 by alfin-efendy"
approved_digest: "sha256:d3cddb05a95bfe50f0c33e94f7ddaf5eff338bf11aecc415e941f4efe1713ad8"
language: id
published: []
tickets: docs/specs/2026-12-17-docs-restructure-parity-audit/tickets/
tracker: local
tracker_epic: ""
---

# Rewrite the project documentation into specs, ledgers and tickets traced to the reference

## Summary

All of Ryuzi's planning documents, specs, decision records and tickets are rewritten into the formats of the `brainstorming` and `to-ticket` skills. The result is one root spec and fifteen family specs (F01 to F15). In them, every capability of the reference (Claude Code 2.1.337) is one requirement with a scope, and a separate ledger says whether Ryuzi has it, with proof. Agents are the main readers. Today the ticket check boxes, headers and the register disagree with the code, and the owner cannot tell what is finished. The work happens on a new branch in a new worktree. `.scratch/` is deleted after the new documents are merged.

## Intent and success

The owner's words: "ubah format dokumentasi project ini untuk plan, spec, dan adr sesuai dengan skill /meditap-dev:brainstorming audit juga ticket-ticket, plan, atau task existing di @.scratch\ dan @docs\ untuk checklist nya kemungkinan banyak terlewat ... untuk mengetahui source of truth dari pengerjaan rewirte D:\Documents\repo\reference\claude-code-2.1.337 ke project ini yang harus nya 1:1 dengan pengecualian bagian provider yang agnostic ke claude, codex, antigravity, dan opencode".

On rewriting everything: "tidak apa di tulis ulang semua nya agar tidak terjadi lagi dan rapih, nanti lo kerjakan di worktree dan branch baru, ini akan di pakai oleh agent".

On the old archive: "hapus saja karena sudah kita tulis ulang dengan format yang baru lebih rapih dan lebih bisa ke trace sesuai ekspektasi gw".

Ryuzi is a 1:1 rewrite of the reference's observable behaviour. Provider access, which is agnostic across Claude, Codex, Antigravity and OpenCode, is the only intended difference. The documents must let an agent trace each reference capability to a requirement, its state, its proof and its ticket.

- **SC1** `make docs-check` exits 0 on `main` after the fast-forward. `spec.mjs check` passes on all 17 spec files, and `tickets.mjs check` passes on every ticket set.
- **SC2** 30 reference items are picked at random from the surface lists. For each, an agent finds its requirement and scope by reading only the family's `research/surface.md` and `spec.md`. For an item whose scope is `in` or `own`, the agent also finds its state and its open ticket in `ledger.md`.
- **SC3** The migration report accounts for every item of every old ticket in `.scratch/`, counted as R23 says. Each item maps to a requirement or is dropped with a reason. The number of items equals the count recorded when the report was started.
- **SC4** The full test suite passes on the branch tip before the fast-forward, with at least as many tests as `main` had when the branch was rebased in phase 5.
- **SC5** In `index.md`, each family's counts per scope add up to its number of requirements, withdrawn ones included. Its counts per state add up to its number of requirements whose scope is `in` or `own`.

## Goals, non-goals, anti-goals

- Goal: one traceable source of truth for the 1:1 rewrite, from reference capability to requirement, state, proof and ticket.
- Goal: documents an agent can check mechanically, so they cannot drift from the code without a failing check.
- Non-goal: closing any parity gap. Tickets for the gaps are written, not built.
- Non-goal: measuring the reference again. Rows the earlier work did not measure stay `unmeasured`.
- Anti-goal: the state of a capability kept only in hand-ticked boxes or free-text comments. That is how the old tickets went stale. Tickets keep their acceptance check boxes, as the ticket format requires, but the state of a requirement lives in `ledger.md` with its proof.
- Anti-goal: a requirement or a ledger row that summarises a decision record in new words. A row cites the ADR instead.

## Requirements

### Layout and the root spec

- **R1** After the cutover, `docs/` holds only `adr/` and `specs/`. Every spec lives at `docs/specs/<YYYY-MM-DD>-<spec_id>/spec.md`.
- **R2** A root spec with spec_id `product-parity` holds the rules every family follows:
  - the parity rule (D4);
  - the first-release scope baseline (D6) and the host phase rule (D5);
  - the order of the families;
  - the six acceptance seams of the old whole-product spec, named so that their ids do not clash with the screen ids `S<n>` of the spec format;
  - the milestones, as an order of work and not as gates;
  - the formats of the requirement row, the ledger, the surface list and the index;
  - the citation forms of Constraints;
  - the allowlist of R17;
  - the reference extraction method;
  - the check command and the ledger update rule (R16).
- **R3** Fifteen family specs exist, with the spec_ids listed under Constraints. Each family folder holds these files:
  - `spec.md` and `ledger.md`;
  - `research/surface.md`, `research/register.md` and `research/verification.md`;
  - `research/interaction-contract.md`, when the old interaction contract describes the family;
  - `tickets/`.

### Requirements, scope and the surface list

- **R4** A family spec lists its requirements as table rows `| **R<n>** | <capability> | <reference evidence> | <scope> |`. Each row names one capability that a user or a script can observe. Each capability belongs to exactly one family, and another family cites it as `fNN/R<n>`.
  - Given the Bash tool's timeout is described in F08, when F05 needs it, then F05 cites `f08/R<n>` and does not repeat the row.
- **R5** The scope of a row is one of the four values under Constraints. Some capabilities depend on a host or on the hosted services of the reference's vendor, and a later Ryuzi server or web app can serve them. Their scope is `deferred: server and web-app phase`. A `not-copied` row is written as a withdrawn row, in the form under Constraints, so that the spec and ticket scripts skip it.
- **R6** `research/surface.md` lists every item that the extraction method of the root spec returns for the family, of the kinds under Constraints. Each item names its reference evidence and the requirement that owns it, withdrawn or not. The file ends with a completeness statement: what was searched, and what was not reached.

### Ledger, deviations and the index

- **R7** `ledger.md` has one row per requirement whose scope is `in` or `own`, in the shape and with the states under Constraints.
  - A `delivered` row names proof that exists, in a proof form under Constraints.
  - A `measured` row names the fixture or the evidence id that records the reference's behaviour.
  - A `partial`, `measured` or `unmeasured` row names an open work ticket of the family's ticket set.
  - A `partial` row also states its gap.
- **R8** An `in` row whose behaviour Ryuzi builds differently from the reference carries `Deviates: ADR NNNN` in its scope cell, written `in; Deviates: ADR NNNN`. The ADR stays in force until the owner changes it.
- **R9** `make docs-index` writes the root folder's `index.md` from the specs, ledgers and tickets, and reads nothing outside the repository. It shows these, per family:
  - the count of requirements per scope, and per state;
  - the number of open tickets, which are tickets whose status is neither `done` nor `cancelled`;
  - every `Deviates:` row;
  - every ledger row whose proof carries the `(evidence missing)` marker.
- **R10** A second agent checks at least 20 rows of each family spec against the reference and the code, or all rows when there are fewer. This happens before the spec is shown to the owner for approval. The agent records each mismatch and its fix in the family's `research/verification.md`.

### Decision records

- **R11** All 69 ADRs take the form under Design. Their numbers and file names do not change. New records continue at `0070`.
- **R12** The restructure moves the sentences of each old ADR into the new sections and does not reword them. Every number, text in backticks, link target, evidence id and test name of the old text at the base commit appears in the new text. The only exception is a reference to an old ticket id or an old path, which is replaced as R17 describes.
- **R13** ADR 0020 keeps the sentence that starts with "The line is `", with the quoted line unchanged, because `tests/print.rs` reads it.
- **R14** Every ADR has the `Status`, `Date`, `Decided by`, `Kind`, `Deviates from reference`, `Spec`, `Amends`, `Amended by` and `Superseded by` lines. Their values follow the rules under Constraints.
- **R26** The cutover adds ADR `0070`. It records the move from tickets and clearance records to specs and ledgers (D11, D16, R16). It supersedes ADR 0029, and it amends ADR 0011 where 0011 names clearance files. The ADR form, the three-test triage and the Context, Decision and Options sections of `decision-records.md` apply to it.

### Tickets

- **R15** Each family has an epic and tickets in the `to-ticket` format. Every requirement that is not withdrawn is covered by at least one story, task or bug, as `tickets.mjs` requires:
  - A `partial`, `measured` or `unmeasured` requirement is covered by a work ticket.
  - All `delivered` requirements of the family are covered by one task titled "Delivered before this plan", with status `done`. Its body points at the proofs in `ledger.md` and adds no work (D29).
  - All `deferred` requirements of the family are covered by one story with status `draft`, for the server and web-app phase.
  - A `not-copied` requirement is withdrawn and gets no ticket.
- **R16** A later change that lands a behaviour updates the state and proof of its rows in `ledger.md`. The same change runs `make docs-index` and commits the new `index.md`. `AGENTS.md` and the root spec both state this rule.

### Cleanup and conventions

- **R17** No tracked text file contains an old ticket id or an old documentation path, except where the allowlist of the root spec permits it. The old ids are `C01` to `C15` and `P01` to `P60`. The old paths are `.scratch/`, `docs/plans/` and `docs/agents/`. The allowlist names each allowed file, or each allowed text in a file, with its reason. It has three kinds of entry:
  - this spec's folder, which describes the old layout on purpose;
  - a string literal in a `.rs` file, because changing it may change behaviour or a test;
  - a fixture value that a test reads, or that records what was sent to or received from the reference, such as a probe header name.

  Each other old mention is replaced by the new requirement or ticket id, or by plain words when it is only history. This covers documents, comments in `.rs` files and the prose fields of fixtures that no test reads. The word "plans" where it means plan mode is never changed.
- **R18** `make docs-check` runs the checks 2 to 7 listed under Design, offline, and changes no file. It does not build Ryuzi or run Ryuzi's tests. It exits 0 when every check passes. Otherwise it exits non-zero and lists each failure with its file and line.
- **R19** The path check fails in two cases:
  - a repository path cited in `docs/` does not exist, where a repository path is defined under Constraints;
  - a test function named in a proof cell is not in the named file.

  The path check skips this spec's folder, which cites the old paths on purpose.
- **R20** `AGENTS.md` is rewritten:
  - the "Agent skills" section points at `docs/specs/`, the `meditap-dev` skills, the check command and the ledger update rule (R16);
  - it takes over the content of `docs/agents/domain.md`, which points at `GLOSSARY.md` and `docs/adr/`.

  The documentation paragraph of `CONTRIBUTING.md` names `docs/adr/` and `docs/specs/`.
- **R21** `CLAUDE.md` and `GEMINI.md` are deleted. `AGENTS.md` is the only instruction file.
- **R22** The content of `docs/plans/` moves as the table under Design says. Then `docs/plans/` and `docs/agents/` are deleted.
- **R23** The scope of every old ticket in `.scratch/` is carried over as requirements. The old tickets themselves are not copied. A migration report maps each item of each old ticket to a requirement, or names the reason it was dropped. The items are counted this way:
  - each Delivery box is one item;
  - an old ticket without a Delivery section is one item as a whole, such as a C ticket whose scope is a measurement.

  When the report is started, it records the item count and the list of `.scratch/` files with the SHA-256 of each. The report stays in `.agent-work/`, and the cutover commit message states its totals.
- **R24** `.scratch/` is deleted from the owner's checkout only after all of these:
  - the branch is merged;
  - every check passes on `main`;
  - the owner has said yes to a preview that lists its folders and its size.
- **R25** The work happens on branch `docs/rewrite-specs` in worktree `.worktrees/docs-rewrite-specs`. `main` changes only by a fast-forward after every check and the full test suite pass. Nothing is pushed.

## Current state

Thirteen read-only agents surveyed the repository and the reference on 2026-12-17. Their notes are in `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\`, one per area, with full tables in the `*.detail.md` files beside them. The notes are a reading, not proof. R10 exists because of that.

Documents:

- `docs/adr/` holds 69 records in a prose form of their own. 58 open with "Accepted <date>", and none has Context, Decision or Options headings. 51 carry a `Kind:` line, and about 10 of them say "deliberate difference". About 4,100 links point at the records. `tests/print.rs` reads ADR 0020.
- `docs/plans/` holds six documents: the delivery map `README.md` of about 100 KB, the product design, the interaction contract, the ticket index, the roadmap and the compatibility register. The register, 943 KB, is the inventory of the reference. No script reads these paths.
- `docs/agents/` holds the local tracker rules (`issue-tracker.md`), the status labels (`triage-labels.md`) and `domain.md`.
- `.scratch/` has been untracked since commit `616b796b`. It holds four feature folders, about 78 tickets, 223 clearance files, 14 wave reports and evidence notes. Tickets C01 to C15 measure the reference, and P01 to P60 deliver behaviour.
- In the tickets, Comments make up 52% of the 4.6 MB of text and Delivery sections 2.4%. 24 tickets have no Delivery section and 28 have only two boxes.
- ADR 0011 (clearance records) and ADR 0029 (when a ticket is cleared) are process decisions for the old tracker.

Checklist truth over the P tickets (259 boxes):

| Checked and backed | Done but unchecked | Partly done | Not started | Deferred |
|---|---|---|---|---|
| 78 | 21 | 65 | 85 | 10 |

The `Integrated`, `Clearance`, `Blocked by` and `Status` headers are stale in most tickets whose code landed after wave 10. About 28 tickets have checklists much narrower than their own scope.

The reference against Ryuzi, 484 capabilities traced:

| Covered | Partial | In the register only | Missing everywhere | Deferred | Vendor-specific | Not applicable |
|---|---|---|---|---|---|---|
| 173 | 106 | 75 | 79 | 23 | 22 | 6 |

Examples of gaps the register does not even list:

- 25 of 35 hook events;
- 159 of 207 settings keys;
- 68 of 80 `system` record subtypes;
- the control subtypes: 111 in the reference's subtype list, and 177 distinct names over all call sites;
- the keybinding table (about 179 actions in 32 contexts).

36 of the 63 built-in slash commands that Ryuzi lists do nothing on Enter.

Evidence: 77 of the 649 evidence ids that the fixtures cite are missing from `D:\Documents\repo\reference\claude-code-2.1.337\evidence\`. Only 20 evidence folders are newer than 2026-12-14.

Instruction files: `CLAUDE.md` and `GEMINI.md` only point at `AGENTS.md`. The reference loads `AGENTS.md` as project instructions when a project has no `CLAUDE.md`. Its module `chunk-s73cn1e7.js` reads: "AGENTS.md as project instructions: by default loaded where the project has no CLAUDE.md".

## Constraints

- Language of every document: English, as `CONTRIBUTING.md` requires. The front matter key `language` names the language to talk to the owner in, which is `id` in every spec.
- Base: `main` at `74b054fb`, or the tip of `main` when the branch is created.
- Branch `docs/rewrite-specs`. Worktree `.worktrees/docs-rewrite-specs`.
- Spec folders: `docs/specs/<YYYY-MM-DD>-<spec_id>/`, dated on the day each folder is created.
- spec_ids: `docs-restructure-parity-audit` (this spec), `product-parity` (root), `f01-cli-and-print`, `f02-terminal-interaction`, `f03-command-and-mention-discovery`, `f04-provider-access-and-models`, `f05-turns-and-streaming`, `f06-sessions-and-history`, `f07-context-and-memory`, `f08-actions-and-tools`, `f09-settings-and-policy`, `f10-extensions-and-hooks`, `f11-peer-and-control-protocols`, `f12-background-and-delegated-work`, `f13-host-handoff`, `f14-hosted-capabilities`, `f15-distribution-and-support`.
- Scope values in `spec.md`:
  - `in`: built 1:1. With a deviation: `in; Deviates: ADR NNNN`.
  - `deferred: <phase>`. The host phase is written `deferred: server and web-app phase`.
  - `not-copied`, written as `Withdrawn (<YYYY-MM-DD>: not-copied: <reason>, <source>)`. The reason is one of `vendor-hosted`, `identity` or `not applicable`. The source is `ADR NNNN` or a decision row of the root spec.
  - `own: ADR NNNN`, for behaviour that exists only for Provider-agnostic access.
- Ledger row: `| R<n> | <state> | <proof or gap> | <ticket or —> |`. The states:
  - `delivered`: Ryuzi has the capability, and a proof shows it.
  - `partial`: Ryuzi has part of it. The row states the gap.
  - `measured`: a fixture or an evidence folder records the reference's behaviour, and Ryuzi does not have it yet.
  - `unmeasured`: nothing records the reference's behaviour, and Ryuzi does not have it.
- Proof forms: `<test file>::<test function>`, `<fixture path>` or `evidence <id>`, where the id names a folder under the reference's `evidence\` folder. Several proofs are separated by `; `. A proof whose evidence folder is missing on the day the row is written carries ` (evidence missing)`. The writer of the row sets the marker, and no check reads the evidence folder.
- Reference evidence form: `<chunk file name>: "<quote of at most 15 words>"`.
- Surface item kinds: `option`, `subcommand`, `slash-command`, `keybinding-action`, `setting-key`, `env-var`, `hook-event`, `tool`, `tool-input-key`, `message-subtype`, `control-subtype`, `other`.
- Citation forms: a requirement in a family spec is `fNN/R<n>`. A decision row of the root spec is `product-parity/D<n>`. A ticket is `<spec_id>/<NN>`, as `to-ticket` names it.
- A repository path is a text in backticks, or a Markdown link target, that starts with a top-level entry of the repository. The top-level entries are those `git ls-files` lists, such as `src/`, `tests/`, `fixtures/`, `docs/`, `tools/` or `Cargo.toml`. A text holding `<`, `*` or `...` is not a path. A relative link target is resolved from its file's folder, and an anchor after `#` is not checked.
- The task "Delivered before this plan" is written with status `done` by `to-ticket`. It is the one exception to the ticket format's rule that the `implementation` skill sets `done`.
- ADR line values:
  - `Kind` starts with `parity`, `deliberate difference`, `process` or `delivery scope`. The rest of the old `Kind:` text follows unchanged. When the old text has no `Kind:` line, the value chosen ends with `(agent's call)`.
  - `Deviates from reference` is `no` or `yes: <what>`.
  - `Decided by` keeps the old text's wording ("as an owner ruling", "under owner delegation"). It is `not recorded` when the old text names nobody.
  - `Date` comes from "Accepted <date>". Without one, it is the date of the commit that added the file, followed by "(date of the first commit)".
  - `Status` is `accepted`, or `superseded by NNNN`.
  - `Spec` names the rows the ADR decides, in the citation forms, separated by `; `. It is `none` when no row cites the ADR.
  - `Amends`, `Amended by` and `Superseded by` come from the old text, plus the links of R26. Each is `none` when there is no link.
- The restructure of the ADRs departs from the rule of `decision-records.md` that an existing record is never rewritten. The owner decided it (D1, D10). Numbers and file names stay, and the comparison of R12 keeps every value.
- Old-id pattern for the check: `\b(C(0[1-9]|1[0-5])|P(0[1-9]|[1-5][0-9]|60))\b`, case-sensitive.
- Verification sample: at least 20 rows per family, or all rows when there are fewer.
- A family spec is approved through `spec.mjs approve` only, after the owner's yes to that file.

## Approaches considered

1. **A root spec and one spec per family (chosen).** Tracing from a reference capability to its requirement, ticket and test follows the capability families. Each spec stays small enough for an agent to read in one pass. The digests change one family at a time, and agents can work on families in parallel. The cost is 16 folders and 16 approvals, and a rule for capabilities that touch two families (R4).
2. One spec and one epic for the whole product. Rejected: about 480 requirement rows and 150 to 250 tickets in one file and one epic are too large for an agent to read whole. One change would alter the digest of everything, and parallel agents would collide in one file.
3. One spec per milestone, M0 to M7. Rejected: capabilities belong to families, and milestones are a plan that changes. ADR 0029 already stopped using milestones as gates. A capability that moves between milestones would break its trace.

## Design

### Layout

```text
docs/
  adr/                                   0001-0069 restructured, new records from 0070
  specs/
    <date>-docs-restructure-parity-audit/   this spec and its tickets
    <date>-product-parity/
      spec.md                            rules, scope baseline, family order, extraction method
      index.md                           generated by the check command; never edited by hand
    <date>-f01-cli-and-print/
      spec.md                            requirements (approved)
      ledger.md                          state, proof or gap, ticket per requirement (not approved)
      research/surface.md                every reference item of the family, with its owning requirement
      research/register.md               the family's part of the old compatibility register, verbatim
      research/interaction-contract.md   the family's part of the old interaction contract, verbatim, when it has one
      research/verification.md           the second agent's sample check (R10)
      tickets/                           00-epic.md and NN-<slug>.md (R15)
    ... the same for f02 to f15
tools/docs-check/                        the check command, a dev-only package like the other tools
AGENTS.md, CONTRIBUTING.md               rewritten (R20); GLOSSARY.md changes only if a domain term changes
```

`spec.md` and `ledger.md` are separate files because `spec.mjs approve` digests the whole of `spec.md`. A state inside `spec.md` would force a new approval at every landing. `spec.md` holds what must exist, and changes only when the reference or a decision changes. `ledger.md` holds what exists now, and changes in the change that lands the behaviour.

### What each old document becomes

| Old document | New home |
|---|---|
| `.scratch/full-product/spec.md` | The root spec. Its F01 to F15 stories open the family specs. Its six acceptance seams go to the root spec's testing decisions. |
| `docs/plans/001-product-design.md` | The root spec's design. An architecture rule that passes the three-test triage of the decision-records reference becomes a new ADR. |
| `docs/plans/interaction-contract.md` | Split verbatim by family into `research/interaction-contract.md`. The requirement rows cite its sections. |
| `docs/plans/compatibility-register.md` | Split verbatim by family into `research/register.md`. The requirement rows cite its sections. |
| `docs/plans/README.md` | Not carried over: the generated `index.md` and the epics replace it. Each decision it holds moves to the root spec's decision log, or to a new ADR when it passes the three-test triage. |
| `docs/plans/ticket-breakdown.md` | Not carried over: the epics' generated plan and coverage replace it. |
| `docs/plans/roadmap.md` | The root spec's out-of-scope section. A hosts spec is written in the server and web-app phase. |
| Old C and P tickets | Not copied. Their scope becomes requirements and new tickets (R23). |
| `.scratch/provider-accounts`, `multi-provider-chat`, `terminal-customization` | Folded into F04, F05, F02 and F03. |
| Clearances, wave reports, evidence notes, handover, review and verification notes | Deleted with `.scratch/` (R24). What an agent needs from them, such as evidence ids and test names, is cited in the rows. |
| `docs/agents/*.md` | `issue-tracker.md` is replaced by the skills' formats and the root spec's rules. `triage-labels.md` is replaced by the ticket statuses of `to-ticket`. `domain.md` moves into `AGENTS.md`. |

### The root spec

The root spec is a standard spec with `size: standard`. Its requirements are the rules of R2. Its decision log holds the owner's scope rulings, which `not-copied` and `deferred` rows cite. Its out-of-scope section names the host phase. The extraction method lists the searches over the reference modules that produce each family's surface list, so that another agent can run them again.

### ADR form

```markdown
# 0020. <the old title, unchanged>

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: parity, <the rest of the old Kind text>
- Deviates from reference: no
- Spec: f05/R12; product-parity/D4
- Amends: 0009
- Amended by: 0040
- Superseded by: none

## Context
## Decision
## Options not chosen
## Consequences
## Evidence
```

An ADR whose old text names no alternative says "None recorded" under Options not chosen. Nothing is invented to fill a section. An ADR without an old `Kind:` line gets one, and that choice is marked as the agent's, so that the owner sees it on the deviation list.

### Tickets

Tickets follow the `to-ticket` format exactly: one epic and `NN-<slug>.md` files per family, `covers` holding requirement ids, sizes XS to M, and acceptance criteria as check boxes. Each family's set holds three kinds of ticket (R15):

- work tickets for the `partial`, `measured` and `unmeasured` requirements;
- one `done` task, "Delivered before this plan", that covers the `delivered` requirements;
- one `draft` story that covers the `deferred` requirements.

The owner reads progress from `index.md`, which is generated from the ledgers.

### The check command

`make docs-check` and `make docs-index` run `tools/docs-check`. The spec and ticket format checks run with the skills' own scripts. `make docs-check` itself runs checks 2 to 7:

1. Format: `spec.mjs check` on every spec and `tickets.mjs check` on every ticket set (run with the skills).
2. Ledger: every requirement whose scope is `in` or `own` has one ledger row. Every test and fixture proof exists. Every open row's ticket exists and covers it. Every ADR a row cites exists.
3. Surface: every item names a requirement, withdrawn or not, that exists in the same spec.
4. Paths: every repository path cited in `docs/` exists, outside this spec's folder (R19).
5. ADRs: numbers are consecutive, the required lines and sections are present, every `Superseded by` names an existing ADR, and the ADR 0020 sentence of R13 is present.
6. Old ids and paths: none outside the allowlist (R17).
7. Index: the committed `index.md` equals the one `make docs-index` would write.

The ADR restructure has a separate one-time check that compares each ADR with its text at the base commit (R12). Its report goes with the migration and is not part of `make docs-check`.

## Behaviour, edge cases and errors

- A capability that serves two families belongs to the family whose story it serves first. The other family cites it.
- A reference item with no behaviour a user or script can see, such as an internal flag, is grouped with similar items under one `not-copied: not applicable` row.
- A group of settings keys or environment variables with one shared behaviour shares one requirement. Every key is still listed in `surface.md`.
- A proof whose evidence folder is missing keeps its citation and carries the `(evidence missing)` marker, so it appears on the list of `index.md`. The evidence is not recovered.
- A test renamed or moved by the architecture refactor fails the path check until the proof cell is updated. The fix is a prefix replacement.
- A fixture value that a test reads, or that records what was sent to or received from the reference, is not edited when it holds an old id. It goes on the allowlist with its reason. A prose field of a fixture that no test reads is edited.
- An old ADR that names an old ticket in a link gets a link to the new requirement or ticket. A mention that is only history becomes plain words.
- A family whose rows are all `deferred` has a ledger with no rows. Its ticket set holds the epic and the `draft` story.
- A family whose rows are all withdrawn has no live requirement, and `spec.mjs check` refuses it. Its writer stops, and the owner decides where its rows go.
- `.scratch/` with changes made after the preview is not deleted. A new preview is shown first.
- A family spec that fails `spec.mjs check` is not shown for approval.

## Testing decisions

- `tools/docs-check` is tested at its command-line seam, like the other packages under `tools/`. Each check gets a small document tree that passes and one that fails. Under ADR 0011 the package passes `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and its tests.
- The one-time ADR comparison (R12) produces a report per ADR that a reviewer reads. It is not a permanent test.
- The full test suite runs once on the branch tip, through the window-less runner. The cutover changes comments in `.rs` files, prose fields of fixtures and the ADR that `tests/print.rs` reads.
- The correctness of each requirement row against the reference is not tested automatically. The sample check of R10 and SC2 stand in for it.

## Rollout

| Phase | Work | Owner's gate |
|---|---|---|
| 0 | After the owner approves this spec, it is the first commit on branch `docs/rewrite-specs`, in `docs/specs/2026-12-17-docs-restructure-parity-audit/`. Then `to-ticket` breaks it into migration tickets. | Yes to this spec, then yes to its ticket set |
| 1 | The root spec and `tools/docs-check`. | Yes to the root spec |
| 2 | The fifteen family specs, in parallel, each with its verification sample (R10). | Yes to F01 as a sample, then one yes to the other 14, listed with their digests |
| 3 | The 69 ADRs, after the family specs, because the `Spec` lines point at their rows. | The owner reviews the deviation list in `index.md` when convenient |
| 4 | The tickets of each family, through `to-ticket`. | Yes to the ticket sets, which may be given together |
| 5 | Cutover, done last after a rebase onto `main`, because the owner's architecture refactor runs at the same time. It covers R17, R20, R21, R22 and R26, all checks and the full test suite. | None |
| 6 | A fast-forward of local `main`, as the owner's delegation of 2026-12-16 allows. Nothing is pushed. | None |
| 7 | The deletion of `.scratch/` (R24). | Yes to the preview |

Backing out: until phase 6, `main` is untouched, and abandoning the branch removes everything. Until phase 7, `.scratch/` is still on disk.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | Rewrite every plan, spec, ADR and ticket | rewrite all; new format for new documents only | new format for new documents only | user |
| D2 | Work in a new worktree on a new branch | worktree and branch; the main checkout | worktree and branch | user |
| D3 | Agents are the main readers | agents; people | agents | user |
| D4 | Every reference capability is a requirement or has a written reason | strict rule; best effort | strict rule | user |
| D5 | Host-dependent capabilities are done in the server and web-app phase, after the CLI and the engine are finished | that phase; the first release | — | user |
| D6 | The rulings of 2026-12-16 are the first-release scope baseline | keep; reopen | keep | user |
| D7 | Delivered work gets a ledger row with proof and no work ticket | no ticket; a done ticket | no ticket | user |
| D8 | Delete `.scratch/` after the rewrite | delete; keep locally | keep locally | user |
| D9 | Delete `.scratch/` only after the merge, the checks and a preview | at the end; earlier | at the end | agent's call |
| D10 | Restructure ADRs by moving sentences, keeping numbers and file names | move sentences; reword | move sentences | user |
| D11 | A root spec and one spec per family | per family; one spec; per milestone | per family | user |
| D12 | Specs live in `docs/specs/` | `docs/specs/`; `docs/plans/` | `docs/specs/` | agent's call |
| D13 | No committed map from old ids to new ids | no map; a map | a map | user |
| D14 | Delete `docs/plans/` and `docs/agents/` | delete; keep | delete | user |
| D15 | A check that every cited path exists | check; no check | check | user |
| D16 | Requirements in `spec.md`, states in a separate `ledger.md` | two files; one file | two files | agent's call |
| D17 | A surface list per family for mechanical completeness | surface list; requirements only | surface list | agent's call |
| D18 | `tools/docs-check` as a dev-only Rust package | Rust package; script | Rust package | agent's call |
| D19 | Branch and worktree names follow the repository's `<area>/<slug>` pattern | `docs/rewrite-specs`; other | `docs/rewrite-specs` | agent's call |
| D20 | Merge by fast-forwarding local `main`, without a push | fast-forward; leave for the owner | fast-forward | agent's call |
| D21 | Delete `CLAUDE.md` and `GEMINI.md` | delete; keep as pointers | — | user |
| D22 | The research notes stay in `.agent-work/` and are not committed | uncommitted; committed | uncommitted | agent's call |
| D23 | The verification sample is at least 20 rows per family | 20 rows; all rows | 20 rows | agent's call |
| D24 | The migration report stays in `.agent-work/`, and its totals go into the cutover commit message | uncommitted; committed | uncommitted | agent's call |
| D25 | The root spec renames the six acceptance seams so that their ids do not clash with screen ids | rename; keep the old seam ids | rename | agent's call |
| D26 | `GLOSSARY.md` changes only if a domain term changes; the documentation terms live in the root spec | glossary unchanged; add documentation terms | unchanged | agent's call |
| D27 | A capability that serves two families belongs to the family whose story it serves first | first story; the family with more rows | first story | agent's call |
| D28 | ADR line values come from the old text, with the fallbacks under Constraints (first-commit date, `not recorded`) | fallbacks; leave blank | fallbacks | agent's call |
| D29 | Because `tickets.mjs` requires every requirement to be covered, one `done` task per family, "Delivered before this plan", covers the delivered requirements | one record task per family; delivered capabilities kept out of the requirements | one record task per family | user |
| D30 | Deferred requirements stay live and are covered by one `draft` story per family | live with a draft story; withdrawn | live with a draft story | agent's call |
| D31 | Not-copied requirements are written as withdrawn rows | withdrawn rows; decision rows; out of scope | withdrawn rows | agent's call |
| D32 | String literals in code and fixture values that a test reads or that record the reference's traffic keep their old ids, on the allowlist | allowlist; edit them | allowlist | agent's call |
| D33 | The interaction contract is split verbatim by family, like the register | verbatim; rewritten into the specs | verbatim | agent's call |
| D34 | A new ADR 0070 records the move to specs and ledgers, supersedes 0029 and amends 0011 | new ADR; edit 0011 and 0029 only | new ADR | agent's call |
| D35 | Missing evidence is a marker the row's writer sets, so that `index.md` does not depend on the machine | marker; read the evidence folder | marker | agent's call |

## Left to the builder

- The internal design of `tools/docs-check`, as long as R18 and R19 hold.
- The order in which families are written in phase 2.
- The wording of each capability sentence, as long as it names one observable capability.
- Where the register is cut between families, at its section boundaries.
- The size and split of each ticket within the `to-ticket` rules.

## Out of scope

- Any change of behaviour, and any code change besides comments in `.rs` files and the prose fields of fixtures that no test reads.
- Closing any gap. The tickets are written, not built.
- The move of the terminal program to `apps/cli` and of the fixtures to `tests/fixtures`. That is the owner's architecture refactor.
- Measuring the reference again. Rows without measurements stay `unmeasured`.
- Pushing, and rewriting git history.
- The hosts spec, which belongs to the server and web-app phase.
- Recovering the 77 missing evidence folders.

## Open questions

None.

## Links

- Spec format: `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\brainstorming\references\spec-format.md`
- ADR rules: `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\brainstorming\references\decision-records.md`
- Ticket format: `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\to-ticket\references\ticket-format.md`
- Research notes: `D:\Documents\repo\project\ryuzi\.agent-work\docs-restructure-parity-audit\research\` (not committed, D22)
- ADRs that ADR 0070 amends or supersedes (R26): `docs/adr/0011-tools-clearances-records-and-raw-captures.md`, `docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md`
- ADRs it relies on: `docs/adr/0001-parity-contract.md`, `docs/adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md`
