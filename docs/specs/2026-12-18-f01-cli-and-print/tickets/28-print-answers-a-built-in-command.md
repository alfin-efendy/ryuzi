---
id: f01-cli-and-print/28
type: story
title: "Print mode answers a built-in command and sends nothing"
status: ready-for-agent
blocked_by: []
covers: [R52, R37]
areas: [print/command-dispatch]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Print mode answers a built-in command and sends nothing

## Outcome

A prompt that starts with the name of a built-in command is answered by Ryuzi in print mode and never reaches the Provider as text. Demo path: run `ryuzi -p "/theme"` against the mock Provider. Stdout says that the command isn't available in this environment, and the mock received no request.

## Why

Print mode knows `/add-dir`, `/statusline`, `/list-agents`, `/batch`, `/loop` and the names of workflows (`SHELL_ONLY` and `command` in `apps/cli/src/adapters/input/print.rs`). It sends every other line to the Provider as a prompt. That costs a request, and a script gets the Model's guess instead of the command's answer. Spec: f01-cli-and-print R52, R37.

Static reading of the reference, which the recording confirms or corrects (chunk-7ret7g8y.js, and the same texts in the strings of 2.1.358):

- A command of type `local` with `supportsNonInteractive` runs.
- A command that draws a panel answers `/<name> opens an interactive panel and isn't available in this environment. Run it from the Claude Code terminal instead.`
- Any other built-in name answers `/<name> isn't available in this environment.`
- In stream-json the command and its answer are two records, and the outcome is `unavailable_headless`. Ryuzi already writes this form for `/statusline`.

## Interfaces

Consumes (exists at this ticket's base):
- The command table with its aliases, hidden names and hosted names (`crates/ryuzi-engine/src/domain/command.rs`), and the refusal of a hosted command (ADR 0038).
- The records of a prompt that only the shell runs (`unavailable` in `apps/cli/src/adapters/input/print/records.rs`).

Produces (exact, because 29, 30 and 41 build on it):
- `one table that says for each built-in command how print mode answers it: runs, opens a panel, or is not available`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode with text, json and stream-json output, when each of these prompts is given as the argument, on stdin and as a stream-json user record, then stdout, stderr, the exit status, the records, the Session journal and the number of requests are recorded: `/theme` and `/resume` (panels), `/help`, `/exit`, `/init` (a prompt command), `/stickers`, the hidden name `/sandbox`, one name with arguments that hold a key, `/nosuch`, `/ theme`, and `/theme` with `--disable-slash-commands`. Verify: the new fixture tests/fixtures/print/built-in-commands-refused.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a command that opens a panel in the shell, then text, json and stream-json output answer with the recorded sentence, with `the Ryuzi terminal` for the product's name (ADR 0003), the recorded exit status and no request. Verify: a test at the executable seam compares the fixture and reads the mock's log.
- [ ] AC3 Given any other built-in command that print mode does not run, its aliases and its hidden form included, then the answer is `/<name> isn't available in this environment.` in the recorded records. Given a command that Ryuzi reports as not available (ADR 0038), then that line is the answer. Verify: a test goes through every name of the command table in text output and finds no request.
- [ ] AC4 Given a name that no command has, and a line whose name is a path or no command name, then the prompt is answered or sent as recorded. Given `/debug`, whose prompt the shell already builds, then print mode sends that prompt as the shell does, with the records that the fixture shows for `/init`. A prompt command that Ryuzi's shell does not run yet (`/init`, `/insights`, `/team-onboarding`) gets the answer of AC3, until its own ticket changes its entry of the table. Verify: a test at the executable seam compares the fixture and reads the request.
- [ ] AC5 Given arguments that hold a credential, then no output and no journal line shows it. Verify: a test searches stdout, stderr and the journal for the key.
- [ ] AC6 `/add-dir`, `/statusline`, `/list-agents`, `/batch`, `/loop` and a workflow's name answer as before in every output format, and `/list-agents` answers in json and stream-json too where AC1 shows that form. Verify: their existing tests pass.
- [ ] AC7 The ledger row of R52 cites the new fixture and tests, and its gap names 29, 30 and 41. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec: the executable with argv and pipes against the mock Provider, whose log shows that nothing was sent.

## Edge cases to pin

- A prompt argument joined with stdin: the command's arguments take the joined text or not, as recorded.
- A run with `--resume`: the answer goes into that Session's journal as recorded, and the Session is not changed otherwise.
- No key and no Provider: a command that sends nothing answers without one.

## Scope

Owns: print/command-dispatch.
Touches shared: the writer of the stream-json records.
Out of scope: the commands that print mode runs (29, 30, 41), skills and custom commands (f10-extensions-and-hooks/20), and the print forms that other open tickets build with their command: `/autocompact` (f07-context-and-memory/25), `/config` (f09-settings-and-policy/24), `/goal` (f05-turns-and-streaming/28), `/fast` (f04-provider-access-and-models/23), `/recap` (f06-sessions-and-history/16), `/skill-doctor` (f10-extensions-and-hooks/24), `/reload-plugins` (f10-extensions-and-hooks/40), `/output-style` (f10-extensions-and-hooks/42) and `/mcp` (f11-peer-and-control-protocols/19). Each of them adds its entry to the table.

## Open questions

None.
