---
id: f01-cli-and-print/29
type: story
title: "Print mode runs the built-in commands that need no Model"
status: ready-for-agent
blocked_by: [28]
covers: [R52, R37]
areas: [print/local-commands]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Print mode runs the built-in commands that need no Model

## Outcome

`ryuzi -p "/context"`, `/usage`, `/model`, `/effort`, `/rename`, `/color`, `/focus`, `/clear`, `/reload-skills` and `/exit` do their work and print their answer. Demo path: resume a Session with `ryuzi --resume <id> -p "/rename release notes"`, then list the Sessions. The new name is there and no request was sent.

## Why

The reference runs these commands in print mode (`supportsNonInteractive` in chunk-apeq4vjx.js), and a script uses them on a resumed Session. Ryuzi has each of them in the shell. Spec: f01-cli-and-print R52 and R37 (`local_command`, `local_command_output`).

## Interfaces

Consumes (exists at this ticket's base):
- `one table that says for each built-in command how print mode answers it: runs, opens a panel, or is not available` (from 28)
- What each command does and says in the shell (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when each of the ten commands runs without an argument, with a valid one and with an invalid one, in a new Session and with `--resume`, in text, json and stream-json output, then stdout, stderr, the exit status, the records, the journal and the requests are recorded. Verify: the new fixture tests/fixtures/print/built-in-commands-run.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each case of the fixture, when Ryuzi runs it, then the output has the recorded form with Ryuzi's own values: its Models with their Provider, its prices and its tools. Verify: a test at the executable seam compares each case, the mentioned values set aside by name.
- [ ] AC3 Given stream-json output, then the command and its answer are the recorded records with the recorded subtype, before the recorded result. Verify: the same test compares the records with their keys in order.
- [ ] AC4 Given `/rename`, `/color` or `/model` on a resumed Session, then the next interactive resume of that Session shows the name, the colour and the Model. Given `/clear`, then the next stream-json user record starts with an empty history, and the old Session stays listed. Verify: a test reopens the Session.
- [ ] AC5 Given `/model` or `/effort` with a value that the Session cannot take, then the answer and the exit status are the recorded ones and the Session keeps its value. Given a Model of another Provider and a Session with history, then the run refuses as for `--model` and sends nothing (ADR 0010, ADR 0075). Verify: a test at the executable seam for both.
- [ ] AC6 The ledger rows of R52 and R37 cite the new fixture and tests, and the gap of R37 loses `local_command` and `local_command_output`. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec, with the Session journal read after the run.

## Edge cases to pin

- An alias (`/cost`, `/name`, `/reset`) answers as its command, and the records name it as recorded.
- `/context` before the first Turn of a Session.
- `/exit` as the second of two stream-json user records: the first one's Turn is answered first.

## Scope

Owns: print/local-commands.
Touches shared: the answers of these commands, which the shell and print mode then share.
Out of scope: `/compact` (30), and every command that Ryuzi's shell does not have yet. The ticket that builds such a command adds its entry to the table.

## Open questions

None.
