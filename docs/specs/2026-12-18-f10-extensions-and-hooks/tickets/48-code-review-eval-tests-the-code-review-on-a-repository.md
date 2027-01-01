---
id: f10-extensions-and-hooks/48
type: story
title: "code-review eval tests the code review on a repository"
status: ready-for-agent
blocked_by: [75]
covers: [R76]
areas: [skills/code-review-eval]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: code-review eval tests the code review on a repository

## Outcome

The hidden `code-review eval` subcommands set up, run, show, label, export and find code-review cases. Demo path: run `code-review eval init` in a git repository and read the eval folder it writes.

## Why

Nothing records these forms, and Ryuzi answers them as unsupported. They were a part of ticket 39 and are larger than the rest of it together. Spec: f10-extensions-and-hooks R76.

For each case `run` starts a run of its own with the prompt `/code-review <level> --max-findings <n>` and reads the findings that the review returns. It stops when a custom `/code-review` has taken the bundled one's place, because its findings cannot be read (chunk-6rxf49x5.js). So this ticket waits for 75.

## Interfaces

Consumes (exists at this ticket's base):
- The word `code-review` is listed among the command words of the root parser, and no form of it is built (existing).
- The mock Provider in `tools/mock-provider` (existing).
- The price check before dispatch that `--max-budget-usd` uses (existing, f05/R39).
- `the findings of a review` (from 75)

Produces (exact, because 85 builds on it):
- `the eval commands`: `code-review eval` with `init`, `run`, `show`, `label`, `export` and `find`, their options, their files under `.ryuzi/code-review/eval` and their output.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the hidden `code-review eval` subcommands is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in a git repository the case creates on disk, with the reviewer runs answered by the mock Provider. The forms are `init` (with `--add-cases` from a file and from stdin), `run` (with `--sample`, `--continue` and `--max-cost`), `show` (with `--compare`, `--history`, `--extras`, `--limit`, `--run` and `--json`), `label`, `export` and `find` (with `--resolve`, `--trace`, `--controls-for`, `--limit` and `--path`), each with `--eval-dir` where it takes one. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recorded repositories, then each form writes the eval folder's `config.yaml`, `cases.yaml` and `.gitignore` under `.ryuzi/code-review/eval` where the reference writes under `.claude/code-review/eval` (ADR 0005), the zip `<repo>-evals.zip`, and its printed output and exit status as recorded, with exit status 0 when every case is scored and saved by `run`, 1 for an unknown option or argument, and otherwise 2. Verify: a test per form at AS1 compares the fixture.
- [ ] AC3 Given `run`, then the reviewer's requests are compared by their facts: the Model, the tool names and the number of requests for each case. The reviewer's prompt is Ryuzi's own wording (ADR 0025) and is not compared. Where the recording shows a built-in Model, Ryuzi uses the Active Model, because it has no built-in one (ADR 0020). Verify: a test at AS1 reads the requests at the mock Provider.
- [ ] AC4 Given `run --max-cost` and a Model with a price, then the run stops at the limit as recorded, and `--continue` takes up the cases that are left. Given a Model without a price, then the command refuses before the first request, as `--max-budget-usd` does. Verify: a test at AS1 for each case counts the requests.
- [ ] AC5 The ledger row of R76 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: read the row, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes, a fresh profile and a repository on disk, observed through stdout, the exit status, the files and the requests at the mock Provider.

## Edge cases to pin

- The texts of 2.1.358 point at `/eval-builder`, for example `/eval-builder builds the set with you`. While Ryuzi does not ship that skill (85), such a sentence is left out.
- The forms of 2.1.358 that take a classifier of the vendor's hosted approvals, such as `init <classifier>`, answer that they are not available in Ryuzi (ADR 0022, ADR 0038).

## Scope

Owns: skills/code-review-eval.
Touches shared: none.
Out of scope: The `/code-review` skill itself (75, 76), and `plugin eval` (39).

## Hints (may be stale)

- The reference's commands are in `chunk-bpn1k3jq.js`.
- `apps/cli/src/adapters/input/cli/hidden.rs` holds the command words, and `unsupported()` in `apps/cli/src/adapters/input/cli.rs` ends the unsupported forms.

## Open questions

None.
