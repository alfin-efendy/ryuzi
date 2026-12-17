---
id: docs-restructure-parity-audit/00
type: epic
title: "Rewrite the project documentation into specs, ledgers and tickets traced to the reference"
status: in-progress
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:27f614bd7c2c95183280a0ffb5ab72a739078075985a1859b1b0e6780d778a44"
spec: docs/specs/2026-12-17-docs-restructure-parity-audit/spec.md
spec_digest: "sha256:557cfc5173bc32d29bfe327e08483c9be03bd06f42b07c3f3da215dfcb6faee1"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Rewrite the project documentation into specs, ledgers and tickets traced to the reference

## Outcome

An agent traces every capability of Claude Code 2.1.337 to its requirement, scope, state, proof and ticket by reading one family folder under `docs/specs/`. `make docs-check` shows that the documents agree with each other and with the code. `docs/` holds only `adr/` and `specs/`, the 69 ADRs share one form, and `.scratch/` is gone.

## Why

The old ticket check boxes, headers and register disagree with the code, so the owner cannot tell what is finished. Spec: docs-restructure-parity-audit Summary, Intent and success.

## Success criteria

- SC1: every check passes on `main` after the fast-forward (ticket 43).
- SC2: 30 random reference items are traced through one family's files (ticket 43).
- SC3: the migration report accounts for every item of the old tickets (tickets 02, 07 to 21, 43).
- SC4: the full test suite passes on the branch tip with no fewer tests (ticket 43).
- SC5: the counts of `index.md` add up (tickets 03, 43).

## Binding constraints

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

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Write the root spec product-parity and get the owner's approval | story | none | M | medium | review |
| 1 | 02 Inventory the items of the old tickets before the migration | task | none | S | low | review |
| 2 | 03 Check ledgers, surface lists and the index with make docs-check | task | 01 | M | low | review |
| 2 | 06 Split the register and the interaction contract verbatim into the family folders | task | 01 | S | low | review |
| 3 | 04 Check paths, ADR structure and old ids with make docs-check | task | 01, 03 | M | low | review |
| 4 | 05 Compare each restructured ADR with its text at the base commit | task | 04 | S | low | review |
| 4 | 07 Write family spec f01-cli-and-print with its ledger and surface list | story | 01, 02, 04, 06 | M | medium | review |
| 5 | 08 Write family spec f02-terminal-interaction with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 09 Write family spec f03-command-and-mention-discovery with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 10 Write family spec f04-provider-access-and-models with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 11 Write family spec f05-turns-and-streaming with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 12 Write family spec f06-sessions-and-history with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 13 Write family spec f07-context-and-memory with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 14 Write family spec f08-actions-and-tools with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 15 Write family spec f09-settings-and-policy with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 16 Write family spec f10-extensions-and-hooks with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 17 Write family spec f11-peer-and-control-protocols with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 18 Write family spec f12-background-and-delegated-work with its ledger and surface list | story | 01, 02, 04, 06, 07 | M | medium | review |
| 5 | 19 Write family spec f13-host-handoff with its ledger and surface list | story | 01, 02, 04, 06, 07 | S | medium | review |
| 5 | 20 Write family spec f14-hosted-capabilities with its ledger and surface list | story | 01, 02, 04, 06, 07 | S | medium | review |
| 5 | 21 Write family spec f15-distribution-and-support with its ledger and surface list | story | 01, 02, 04, 06, 07 | S | medium | review |
| 5 | 25 Cut the ticket set of family f01-cli-and-print | task | 07 | M | low | review |
| 6 | 22 Restructure ADRs 0001 to 0023 into the new form | task | 05, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 | M | medium | review |
| 6 | 23 Restructure ADRs 0024 to 0046 into the new form | task | 05, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 | M | low | review |
| 6 | 24 Restructure ADRs 0047 to 0069 into the new form | task | 05, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 | M | low | review |
| 6 | 26 Cut the ticket set of family f02-terminal-interaction | task | 08 | M | low | review |
| 6 | 27 Cut the ticket set of family f03-command-and-mention-discovery | task | 09 | M | low | review |
| 6 | 28 Cut the ticket set of family f04-provider-access-and-models | task | 10 | M | low | review |
| 6 | 29 Cut the ticket set of family f05-turns-and-streaming | task | 11 | M | low | review |
| 6 | 30 Cut the ticket set of family f06-sessions-and-history | task | 12 | M | low | review |
| 6 | 31 Cut the ticket set of family f07-context-and-memory | task | 13 | M | low | review |
| 6 | 32 Cut the ticket set of family f08-actions-and-tools | task | 14 | M | low | review |
| 6 | 33 Cut the ticket set of family f09-settings-and-policy | task | 15 | M | low | review |
| 6 | 34 Cut the ticket set of family f10-extensions-and-hooks | task | 16 | M | low | review |
| 6 | 35 Cut the ticket set of family f11-peer-and-control-protocols | task | 17 | M | low | review |
| 6 | 36 Cut the ticket set of family f12-background-and-delegated-work | task | 18 | M | low | review |
| 6 | 37 Cut the ticket set of family f13-host-handoff | task | 19 | S | low | review |
| 6 | 38 Cut the ticket set of family f14-hosted-capabilities | task | 20 | S | low | review |
| 6 | 39 Cut the ticket set of family f15-distribution-and-support | task | 21 | S | low | review |
| 6 | 40 Replace old ticket ids and old paths in documents and fixture prose | task | 04, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 | M | low | review |
| 6 | 41 Replace old ticket ids and old paths in .rs comments | task | 04, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 | S | medium | review |
| 7 | 42 Rewrite the instruction files, add ADR 0070 and remove the old documentation folders | task | 01, 06, 22, 23, 24, 40, 41 | S | medium | review |
| 8 | 43 Verify the rewritten documentation and fast-forward local main | task | 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42 | S | medium | review |
| 9 | 44 Delete .scratch after the owner's yes to its preview | task | 43 | XS | high | apply |

9 waves; at most 19 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 42 |
| R2 | 01 |
| R3 | 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 |
| R4 | 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 |
| R5 | 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 |
| R6 | 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 |
| R7 | 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 |
| R8 | 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 |
| R9 | 03 |
| R10 | 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21 |
| R11 | 22, 23, 24 |
| R12 | 05, 22, 23, 24 |
| R13 | 04, 22 |
| R14 | 04, 22, 23, 24 |
| R15 | 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39 |
| R16 | 01, 42 |
| R17 | 01, 04, 40, 41 |
| R18 | 03, 04 |
| R19 | 04, 40 |
| R20 | 42 |
| R21 | 42 |
| R22 | 42 |
| R23 | 02, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 43 |
| R24 | 44 |
| R25 | 43 |
| R26 | 42 |
| SC1 | 43 |
| SC2 | 43 |
| SC3 | 43 |
| SC4 | 43 |
| SC5 | 03, 43 |

## Risks and gates

- Owner approvals happen inside tickets. The implementing agent shows the file and its digest, and runs `spec.mjs approve` or `tickets.mjs approve` only after the owner's yes:
  - 01: the root spec;
  - 07: family F01, the sample;
  - 08 to 21: the other 14 family specs, in one yes that lists their digests;
  - 25 to 39: the family ticket sets, which the owner may approve together.
- 08 to 21 wait for 07, because the owner's verdict on the F01 sample may change how the other families are written (spec Rollout, phase 2).
- 40, 41 and 42 start only after branch `docs/rewrite-specs` is rebased onto local `main`. The owner's architecture refactor moves `fixtures/` and the terminal program at the same time (spec Rollout, phase 5). 43 rebases again before its checks.
- 02, 43 and 44 run in the main checkout, because `.scratch/` and `.agent-work/` exist only there. 02 commits nothing: its output stays in `.agent-work/` (spec D24).
- 44 deletes `.scratch/`, which cannot be undone: risk high, gate apply. The owner says yes to the preview.
- 43 fast-forwards local `main` under the owner's delegation of 2026-12-16. Nothing is pushed.
- An allowlist row names a file path. When the owner's refactor moves that file, check 6 fails after the rebase. Changing the row changes the approved root spec, so the ticket that finds it (40 or 41) asks the owner to approve the root spec again.
- Waves 5 and 6 let 15 and 19 tickets start together. The owner caps how many run at once by how many changes they can review.
- Agent's calls:
  - 01 defines the surface row and the allowlist row, and 03 and 04 build against them. So 03 and 04 wait for 01.
  - `make docs-check` prints one failure per line, starting with the file's repository path and line. A ticket then reads the failures of its own folder.
  - Only 43 writes the repository's real `index.md`, because every family ticket would otherwise change the same file. Before 43, a failure of check 7 is expected.
  - 06 waits for 01, which creates the root folder. 06 puts register text that belongs to no family into the root folder's `research/register.md`. It re-points relative link targets so that they resolve from the new folders.
  - The 69 ADRs are restructured in three batches of 23. ADR 0011 is in ticket 22 and ADR 0029 in ticket 23.
  - The ADR comparison is `make docs-compare-adrs`, outside `make docs-check`.
  - The migration report has one inventory (02) and one mapping file per family (07 to 21).
  - The old-id cleanup is split into documents with fixture prose (40) and `.rs` comments (41).
  - 01 only names the decisions of the old documents that pass the three-test triage. 42 writes them as ADRs from `0071` on, because R26 gives `0070` to the move itself.
  - 42 waits for 40 and 41, because the spec makes the cutover the last phase. Deleting `CLAUDE.md` and `GEMINI.md` also changes what the worker CLIs read.

## Out of scope

- Any change of behaviour, and any code change besides comments in `.rs` files and the prose fields of fixtures that no test reads.
- Closing any gap. The tickets are written, not built.
- The move of the terminal program to `apps/cli` and of the fixtures to `tests/fixtures`. That is the owner's architecture refactor.
- Measuring the reference again. Rows without measurements stay `unmeasured`.
- Pushing, and rewriting git history.
- The hosts spec, which belongs to the server and web-app phase.
- Recovering the 77 missing evidence folders.
