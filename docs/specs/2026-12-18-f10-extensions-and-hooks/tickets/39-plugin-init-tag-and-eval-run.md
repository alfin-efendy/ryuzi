---
id: f10-extensions-and-hooks/39
type: story
title: "plugin init, tag and eval run"
status: draft
blocked_by: []
covers: [R64, R65, R76]
areas: [plugins/authoring]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: plugin init, tag and eval run

## Outcome

`plugin init` (alias `new`) scaffolds a plugin, `plugin tag` tags a release, and `plugin eval`, `plugin eval init` and the hidden `plugin test` run and scaffold evaluation cases. The hidden `code-review eval` subcommands set up, run, show, label, export and find code-review cases. Demo path: run `plugin init` in an empty profile and read what it writes.

## Why

Nothing records these forms, and Ryuzi answers them as unsupported. Spec: f10-extensions-and-hooks R64, R65, R76.

## Interfaces

Consumes (exists at this ticket's base):
- The `plugin` parser answers a form it does not know, `init`, `tag`, `eval` and `test` among them, with `ryuzi: unsupported invocation` on stderr, nothing on stdout, and exit status 1 (existing).
- The word `code-review` is listed among the command words of the root parser, and no form of it is built (existing).
- The plugin manifest is read from `.ryuzi-plugin/` first, and from `.claude-plugin/` when the first is missing (existing, ADR 0046 amendment of 2026-12-16).
- The mock Provider in `tools/mock-provider` (existing).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin init`, `plugin tag`, `plugin eval`, `plugin eval init` and `plugin test` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`, through the probe harness (print mode and a terminal on loopback, a fresh home and profile). The cases are: `plugin init` with and without `--description`, `--author`, `--author-email`, `--force` and each component of `--with` (`skills`, `agents`, `hooks`, `mcp`, `lsp`, `output-style`, `channel`), with and without a git identity; `plugin tag` in a git repository on disk for a clean tree, a dirty tree, an existing tag, a plugin whose `plugin.json` and enclosing marketplace entry disagree, `--dry-run`, `--force`, `--message` and `--push` to a bare repository on disk; `plugin eval` and `plugin eval init` (`--bare`, `--eval-dir`, `--interactive`) against the mock Provider; and `plugin test`. A form that the pinned build keeps switched off prints what the recording shows. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an empty profile, then `plugin init` writes the recorded files under the profile's `skills` folder, where the reference writes under `~/.claude/skills/<name>/`, with `.ryuzi-plugin/` where it writes `.claude-plugin/` and Ryuzi's name where the files name the product (ADR 0004, ADR 0046, ADR 0003). Given the recorded repositories, then `plugin tag` creates the tag `{name}--v{version}`, refuses and prints as recorded, and pushes only to the named remote. Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given a plugin with evaluation cases, then `plugin eval` prints the scores, writes its result files and ends with the exit status as recorded, and `plugin eval init` and `plugin test` write and print as recorded. The Model requests of `plugin eval` and of the `plugin eval init` interview are compared by their facts: the Model, the tool names, the number of requests, the grader results, and the request that a grader or interview adds. Their prompt wording is Ryuzi's own (ADR 0025) and is not compared. A file that the form writes for the user to read keeps the recorded text with the substitutions of ADR 0003. Verify: a test per form at AS1 against the mock Provider.
- [ ] AC4 The ledger rows of R64 and R65 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, except the gap that the open question on `--publish-report` leaves, which the row of R65 names until it is answered. Verify: read the rows, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 The reference's behaviour for the hidden `code-review eval` subcommands is recorded as a fixture beside the existing ones, by the same rules, in a git repository the case creates on disk, with the reviewer runs answered by the mock Provider. The forms are `init` (with `--add-cases` from a file and from stdin), `run` (with `--sample`, `--continue` and `--max-cost`), `show` (with `--compare`, `--history`, `--extras`, `--limit`, `--run` and `--json`), `label`, `export` and `find` (with `--resolve`, `--trace`, `--controls-for`, `--limit` and `--path`), each with `--eval-dir` where it takes one. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC6 Given the recorded repositories, then each `code-review eval` form writes the eval folder's `config.yaml`, `cases.yaml` and `.gitignore` under `.ryuzi/code-review/eval` where the reference writes under `.claude/code-review/eval` (ADR 0005), the zip `<repo>-evals.zip`, and its printed output and exit status as recorded, with exit status 0 when every case is scored and saved by `run`, 1 for an unknown option or argument, and otherwise 2. The reviewer's requests are compared by their facts: the Model, the tool names and the number of requests for each case. The reviewer's prompt is Ryuzi's own wording (ADR 0025) and is not compared. Verify: a test per form at AS1 compares the fixture, and the ledger row of R76 names these tests as its proof.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the files and tags. The interview of `plugin eval init` runs at AS2 on conhost.

## Edge cases to pin

- `plugin init` over an existing `.ryuzi-plugin/` with and without `--force`.
- `plugin tag` with no git repository at the path.

## Scope

Owns: plugins/authoring.
Touches shared: none.
Out of scope: Validation (38). Loading the scaffold as a plugin of the key `<name>@skills-dir`, which no row of the spec owns. Publishing the HTML report of `plugin eval` to a hosted service (`--publish-report`, `--no-publish`): the option stays parsed and is answered `ryuzi: unsupported invocation` until the owner answers the open question.

## Hints (may be stale)

`apps/cli/src/adapters/input/cli/plugin.rs` holds the `plugin` parser, `apps/cli/src/adapters/input/cli/hidden.rs` the command words, and `unsupported()` in `apps/cli/src/adapters/input/cli.rs` ends the unsupported forms.

## Open questions

- Which Model grades a `plugin eval` case when `--judge-model` is not given, where the reference's default is `haiku`, and what the cost limits `--max-cost-usd` and `code-review eval run --max-cost` count, because Ryuzi reports a cost of 0 (ADR 0020). AC3 and AC6 are restated once it is answered.
- What `plugin eval --publish-report` does, because the reference publishes the report to its vendor's hosted service and Ryuzi has none (ADR 0003, ADR 0038). AC3 and AC4 are restated once it is answered.
- Whether R76 (`code-review eval`, six forms) moves to a ticket of its own, because it is larger than the rest of this ticket together. AC5 and AC6 move with it.
