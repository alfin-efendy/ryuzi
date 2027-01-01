---
id: f10-extensions-and-hooks/39
type: story
title: "plugin init, tag and eval run"
status: ready-for-agent
blocked_by: []
covers: [R64, R65]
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

`plugin init` (alias `new`) scaffolds a plugin, `plugin tag` tags a release, and `plugin eval` and `plugin eval init` run and scaffold evaluation cases. Demo path: run `plugin init` in an empty profile and read what it writes.

## Why

Nothing records these forms, and Ryuzi answers them as unsupported. Spec: f10-extensions-and-hooks R64, R65.

The hidden `plugin test`, which R65 names too, runs the tests of a mod and not evaluation cases (chunk-kapg4g61.js, `Run a mod's tests`). Whether Ryuzi has mods is the owner's open decision, so the form stays a gap of R65.

## Interfaces

Consumes (exists at this ticket's base):
- The `plugin` parser answers a form it does not know, `init`, `tag`, `eval` and `test` among them, with `ryuzi: unsupported invocation` on stderr, nothing on stdout, and exit status 1 (existing).
- The plugin manifest is read from `.ryuzi-plugin/` first, and from `.claude-plugin/` when the first is missing (existing, ADR 0046 amendment of 2026-12-16).
- The mock Provider in `tools/mock-provider` (existing).
- The helper Model's resolver, and the price check before dispatch that `--max-budget-usd` uses (existing, ADR 0042, f05/R39).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin init`, `plugin tag`, `plugin eval` and `plugin eval init` is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, through the probe harness (print mode and a terminal on loopback, a fresh home and profile). The cases are: `plugin init` with and without `--description`, `--author`, `--author-email`, `--force` and each component of `--with` (`skills`, `agents`, `hooks`, `mcp`, `lsp`, `output-style`, `channel`), with and without a git identity; `plugin tag` in a git repository on disk for a clean tree, a dirty tree, an existing tag, a plugin whose `plugin.json` and enclosing marketplace entry disagree, `--dry-run`, `--force`, `--message` and `--push` to a bare repository on disk; `plugin eval` and `plugin eval init` (`--bare`, `--eval-dir`, `--interactive`) against the mock Provider, with and without `--judge-model`, `--max-cost-usd` and `--no-publish`. A form that the pinned build keeps switched off prints what the recording shows. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an empty profile, then `plugin init` writes the recorded files under the profile's `skills` folder, where the reference writes under `~/.claude/skills/<name>/`, with `.ryuzi-plugin/` where it writes `.claude-plugin/` and Ryuzi's name where the files name the product (ADR 0004, ADR 0046, ADR 0003). Given the recorded repositories, then `plugin tag` creates the tag `{name}--v{version}`, refuses and prints as recorded, and pushes only to the named remote. Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given a plugin with evaluation cases, then `plugin eval` prints the scores, writes its result files and ends with the exit status as recorded, and `plugin eval init` writes and prints as recorded. The Model requests of `plugin eval` and of the `plugin eval init` interview are compared by their facts: the Model, the tool names, the number of requests, the grader results, and the request that a grader or interview adds. Their prompt wording is Ryuzi's own (ADR 0025) and is not compared. A file that the form writes for the user to read keeps the recorded text with the substitutions of ADR 0003. Verify: a test per form at AS1 against the mock Provider.
- [ ] AC4 Given no `--judge-model`, then the helper Model grades the cases, and the Active Model when no helper Model is configured (ADR 0042). Ryuzi has no built-in Model, so the help text names none. Every request goes to the Active Model's Provider with the sign-in in use, and never with an API key that the user declined. Verify: a test at AS1 reads the Model and the sign-in of each grading request at the mock Provider.
- [ ] AC5 Given `--max-cost-usd` and a Model with a price, then the run stops at the limit as recorded. Given a Model without a price, then the command refuses before the first request, as `--max-budget-usd` does. Verify: a test at AS1 for each case counts the requests.
- [ ] AC6 Given `--publish-report`, then the command says on stderr that publishing is not available in Ryuzi, makes no request to any service for it, and keeps the HTML report on disk, where the recording puts it without that option (ADR 0022, ADR 0038). Given `--no-publish`, then nothing changes, because Ryuzi never publishes. Verify: a test at AS1 per option.
- [ ] AC7 The ledger row of R64 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R65 has the state `partial`, with `plugin test` as its only gap. Verify: read the rows, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, the exit status and the files and tags. The interview of `plugin eval init` runs at AS2 on conhost.

## Edge cases to pin

- `plugin init` over an existing `.ryuzi-plugin/` with and without `--force`.
- `plugin tag` with no git repository at the path.

## Scope

Owns: plugins/authoring.
Touches shared: none.
Out of scope: Validation (38). `code-review eval` (48). `plugin test`, which waits for the decision on mods. Loading the scaffold as a plugin of the key `<name>@skills-dir`, which no row of the spec owns. Publishing a report to a hosted service.

## Hints (may be stale)

`apps/cli/src/adapters/input/cli/plugin.rs` holds the `plugin` parser, `apps/cli/src/adapters/input/cli/hidden.rs` the command words, and `unsupported()` in `apps/cli/src/adapters/input/cli.rs` ends the unsupported forms.

## Open questions

None.
