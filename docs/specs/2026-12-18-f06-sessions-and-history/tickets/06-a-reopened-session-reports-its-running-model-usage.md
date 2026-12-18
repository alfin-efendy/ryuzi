---
id: f06-sessions-and-history/06
type: story
title: "A reopened Session reports its running model usage and reopens a shell Session in print"
status: ready-for-agent
blocked_by: [05]
covers: [R11, R13]
areas: [sessions/reopen-print]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: A reopened Session reports its running model usage and reopens a shell Session in print

## Outcome

`modelUsage` of a reopened, continued or forked Session carries the Session's running token counts per Model in the recorded key order, and `-c -p` and `--resume <id> -p` of a shell Session continue it as recorded. Demo path: reopen each and compare with its fixture.

## Why

A reopened Session reports this run's token counts in `modelUsage`, not the running counts (ADR 0049), and no test compares the print reopen of a shell Session. Spec: f06-sessions-and-history R11, R13.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/print-reopen-model-usage.json` and `tests/fixtures/sessions/print-reopen-shell-session.json`, recorded on the reference build 2.1.337 (existing).
- `model_usage` in `apps/cli/src/adapters/input/print.rs`, which writes the 14 keys of a first use and this run's counts, with costs and unknown limits at 0 (ADR 0020, existing).
- A title request after each submitted prompt of a Session that a shell launch created, through `Outgoing::helper_for` (from 05).
- The test `print_refuses_unbound_legacy_and_shell_history_before_dispatch` in `apps/cli/tests/sessions.rs`, which keeps refusing a shell history that is bound to no Provider (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a Turn that completes in print mode or in the shell, when it ends, then the Session's journal holds a usage record with the running token counts per Model (ADR 0049), written after the Turn's last message record. A killed Turn writes none. A fork starts from its parent's counts. The tokens of an answered title request (05) are added under the Model it went to. Verify: a unit test of the journal's usage record, and the tests of AC2 and AC3 read it back through a reopen.
- [ ] AC2 Given the cases `continue`, `resume`, `killedAction`, `tornRecord`, `fork` and steps 1, 2, 3 and 5 of `otherModel` in `tests/fixtures/sessions/print-reopen-model-usage.json`, when each step writes its JSON result, then `modelUsage` has the fixture's Model keys in its order, each entry has the fixture's key order (an entry restored from the record has its 11 keys in the record's order, and 14 when this run used its Model; any other entry has the 14 keys in first-use order), and the token members equal the fixture's running counts. Examples: 24 and 10 after two Turns, and 36 and 15 after three, with a Turn of another workspace's Session not counted. A killed Turn and a Turn whose usage record was cut away are not counted (12 and 5, then 24 and 10). A fork reports its parent's counts plus its own Turn, and a fork of a fork 48 and 20. `usage` stays this run's Turn. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given a Session made in the shell with one prompt and its title request, when `-c -p "<prompt>"` and `--resume <id> -p "<prompt>"` reopen it, then the Session ID and the journal are the shell Session's, and the exit status is 0 and stderr is empty. The request sends the shell Turn as it was sent, then the print prompt as a plain string, and last a role-system message that names the deferred tools and agent types the shell offered and print does not (`EnterPlanMode`, `ExitPlanMode` and `claude-code-guide` in the recording). Later requests keep that message once, as a plain string. The print records carry `entrypoint` `sdk-cli` and the shell's keep `cli`. `modelUsage` has the Session's Model and the title Model, the title Model's entry in the 11-key restored order. Verify: a test at the executable seam compares `tests/fixtures/sessions/print-reopen-shell-session.json`. The functional names and the roles of the messages are compared verbatim, and the notice's wording is Ryuzi's own (ADR 0025).
- [ ] AC4 The ledger rows of R11, R13 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider. AC3 builds the shell Session by the shell seam of 05 or by a journal seeded with the records a shell Turn writes.

## Edge cases to pin

- Not compared: `costUSD`, `total_cost_usd`, `contextWindow`, `maxOutputTokens`, `canonicalModel`, `provider` and `costBasis` values. Ryuzi keeps its own values (ADR 0020 for costs and unknown limits, ADR 0037 for the Model key).
- Which Model a reopen uses without `--model` (`otherModel` step 4) and the attribution reminder that the reference adds on a changed Model are F04's. They are not compared here.
- Request prose (the reminder, the environment and system text) is not compared (ADR 0025).

## Scope

Owns: sessions/reopen-print.
Touches shared: the result writer (F01) and the journal (the usage record).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
