# Implementation driver

This Node 22+ program runs the build step of an initialized implementation run. It calls the skill's `scripts/run.mjs` directly. Only the implementer, verifier and decider are AI processes. The ledger remains the source of truth between stretches.

## Run a stretch

Use a dedicated run clone with a green baseline, a warm build directory and an approved plan. Finish or stop the previous workflow before starting the driver. The driver keeps a PID file in the clone that names the stretch it opened, and keeps that file when it could not close the stretch. The next driver reopens such a stretch with `drive open --again` by itself once that driver is gone. A stretch opened by anything else (a workflow, a person) is reopened only when you add `--again`, after making sure nothing still works on the run.

Copy [driver.example.json](driver.example.json) to a private file outside the checkout. Replace the sample run, paths, ticket selections and account label. From this directory run

```sh
node driver.mjs --config /path/to/run.json --dry-run
node driver.mjs --config /path/to/run.json --once
node driver.mjs --config /path/to/run.json
```

- `--dry-run` starts no process and writes nothing. It prints command templates. The ledger determines the actual order, readiness, risk rows and commit IDs at runtime. Treat the preview as private because it includes the account label.
- `--once` handles one current step for each selected active or ready ticket. A new ticket gets its worktree and first implementer. A verifier can report fixes and record an approval. A held approval merges in a later pass.
- `--again` reopens a stretch that is still open in the ledger and was not opened by a driver of this clone. Use it only when that workflow is gone.
- The default loop continues until no selected ticket can advance or the ledger stops it. Up to `writers` ticket steps run at once, and a free slot takes the step that has waited longest. A merge runs alone: once one is due, nothing new starts until every running worker has finished. The driver waits for the entire suite, including a long one. Run the same command again after settling anything left open.

## Configuration

Use absolute paths with forward slashes. Launcher prefixes are arrays of executable and individual arguments. There is no shell interpolation. Use trusted scripts and a trusted config. The supplied launchers can run workers with broad filesystem permissions. A brief describes the worker's limits and cannot enforce a sandbox.

| Key | Meaning |
| --- | --- |
| `repo`, `run`, `skillDir` | Integration clone, optional spec ID (needed for multiple runs), and implementation skill directory. |
| `launchers` | Prefixes for `codex`, `ryuzi` and `claude`. Each accepts `-Dir`, `-Name`, `-Out`, `-Model`, `-Effort` and `-Minutes`. Writers also get `-Target` and `-TestRoot`. |
| `worktrees`, `targets`, `testRoots` | Dedicated parents for moved worktrees, disposable build directories and disposable short test roots. The first two use `<spec>-<NN>`. The last uses `<first word>-<NN>`. Keep those names unique across simultaneous runs. |
| `buildSeed` | Warm build directory copied into a missing ticket target. Keep it separate from disposable directories. Existing targets survive resumes. |
| `stock`, `reference` | Harness directory with `template` and `TASK-HEADER.md`, and read-only comparator source. Tickets mentioning recording, recorded or harness get a case directory under `stock`. The harness runner is in sibling `tmp/stock-run.ps1`. Build logs and docs-check output use sibling `build` and `fx-target/docs-check`. |
| `testCommand` | Ticket command with `{base}` replaced by the worktree's original commit, including on review or resume. Use `-Level ticket -Base {base}` with the ticket runner. The merge suite comes from run initialization (use `-Level merge`). Reserve `-Level full` for the final gate. Align the configured targets and roots with the runner. |
| `ryuziAccount` | Account label passed only on the Ryuzi command line. Never put a token here. |
| `forbidden` | Optional `git` list (checkouts a writer never writes or runs git in, such as the main checkout) and `read` list (private folders and worker profiles it never reads). Each writer brief names them. Without them the brief says "another checkout" and "private worker profiles". |
| `cap`, `writers`, `minutes` | Optional active ticket limit bounded by the ledger cap, concurrent worker limit (default 8), and positive minutes per role (`implementer`, `verifier`, `decider`, default 60 each). Launchers enforce their own deadlines. |
| `standards`, `ui`, `top` | Reviewer standards, additional screen tickets and high-risk overrides. Use ticket strings such as `"02"`. Screen IDs in covers already select UI guidance. |
| `rowByTicket`, `passes` | Explicit row per ticket takes precedence over `top` and ticket risk. Override any row's `implementer` or `verifier` with `backend`, `model` and/or `effort`. Both passes must use different backends. |
| `onlyTickets` | Optional allowlist of ticket numbers for this stretch. Omit for the full run. An empty list starts no work. Dependencies and the ledger's ready list still apply. |

| Risk | Implementer | Verifier |
| --- | --- | --- |
| low | Ryuzi anthropic::claude-opus-5-5 medium | Codex gpt-6.2-sol high |
| medium (fallback) | Codex gpt-6.2-sol high | Claude claude-opus-5-5 high |
| high | Claude claude-opus-5-5 high | Codex gpt-6.3-astra high |

A new question goes to Claude at high effort. It can rule only from the named sources. Unsettled questions and environment failures go to the orchestrator. Each ticket can receive one decider ruling per stretch and two over the run. A verifier has one extra scoped pass after a ruling or merge failure.

## Inspect the result

Progress goes to stderr. Stdout and `<run folder>/driver-<time>.json` hold the stretch summary. Check `halted`, `left`, `parked`, `decided`, `merged` and worker `counts`. Save `unsaved` reports or verdicts at their indicated paths before continuing. Check `kept` against Git's worktree list. The ledger can still name moved worktrees removed during earlier stretches. Worker files live in `.agent-work/workers`. Exit 0 includes ordinary handoffs. Exit 1 signals an error.

The driver never initializes a run, builds main-checkout tickets, starts another writer beside a detected worker, pushes, opens a PR, updates a tracker or runs final review. A failed ordinary writer can retry once when its worktree was clean and remains clean at the same head. A lost reply after a commit needs inspection. After a green merge the driver saves the ticket's `.agent-work` under `worktree-<NN>`, asks Git to remove the worktree without force, then deletes the ticket build and test directories. A refused removal retains the directories.

## Test

Set `IMPL_PLUGINS_DIR` to the plugin repository root containing `plugins/dev/skills/implementation` and `tests/fixtures/implementation/order-export`. The tests try the local default and report a skip if the dependency is missing. From the project root run

```sh
node --test tools/implementation-workflow/test/
```

Tests use Git and the real ledger in unique temporary repositories. Fake launcher processes read each brief, make fixture commits and return scripted final messages. No real worker, account, build runner or comparator is required. Windows process checks use PowerShell 7 and CIM.
