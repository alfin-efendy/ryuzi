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

The reference, as recorded from 2.1.358 (tests/fixtures/print/built-in-commands-refused.json):

- A command that print mode runs answers with its own text and exit status 0 (`commandTable`).
- A command that draws a panel, such as `/theme`, answers like any other command that print mode does not run. No run printed a sentence about an interactive panel (`theme-arg-text`, `resume-arg-text`, `commandTable`).
- Any other built-in name answers `/<name> isn't available in this environment.`
- In stream-json the answer is one `assistant` record of the Model `<synthetic>` with `local_command_source` and `local_command_outcome` `unavailable_headless`, between `system/init` and `result`. No record repeats the command (`theme-arg-stream-json`). The journal holds the command and the answer as two `system/local_command` records. Ryuzi already writes the stream form for `/statusline`.

## Interfaces

Consumes (exists at this ticket's base):
- The command table with its aliases, hidden names and hosted names (`crates/ryuzi-engine/src/domain/command.rs`), and the refusal of a hosted command (ADR 0038).
- The records of a prompt that only the shell runs (`unavailable` in `apps/cli/src/adapters/input/print/records.rs`).

Produces (exact, because 29, 30 and 41 build on it):
- `one table that says for each built-in command how print mode answers it: runs, opens a panel, or is not available`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/print/built-in-commands-refused.json holds the eleven prompts in every input and output form, every name of the command table, unknown names and paths, and runs with `--resume`, without a key and without slash commands, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a command that opens a panel in the shell, then text, json and stream-json output answer `/<name> isn't available in this environment.` in the recorded records, with exit status 0 and no request (`theme-arg-json`, `resume-arg-text`). Verify: a test at the executable seam compares the fixture and reads the mock's log.
- [ ] AC3 Given any other built-in command that print mode does not run, its aliases and its hidden form included, then the answer is `/<name> isn't available in this environment.` in the recorded records. Given a command that Ryuzi reports as not available (ADR 0038), then that line is the answer. Verify: a test goes through every name of the command table in text output and finds no request.
- [ ] AC4 Given a name that no command has, then the prompt is sent to the Provider as typed. A system reminder stands before it when the name holds only ASCII letters, digits, `:`, `_` and `-`, and says that no command of that name is available and that it did not run (`nosuch-arg-json`, `colon-name`, `disk-folder`). Ryuzi words the reminder itself (ADR 0025). Given a line such as `/src/main.rs`, `/usr/bin/env is here`, `/no.such`, `/`, `//theme`, `/ theme`, ` /theme` or `please /theme`, then it is sent with no reminder (`path-file`, `space-theme-arg-text`, `leading-space`). Given `/debug`, whose prompt the shell already builds, then print mode sends that prompt as the shell does, with the records that the fixture shows for `/init` (`init-arg-stream-json`, `keep-debug-stream-json`). A prompt command that Ryuzi's shell does not run yet (`/init`, `/insights`, `/team-onboarding`) gets the answer of AC3, until its own ticket changes its entry of the table. Verify: a test at the executable seam compares the fixture and reads the request.
- [ ] AC5 Given arguments that hold a credential, then no output and no journal line shows it. Verify: a test searches stdout, stderr and the journal for the key.
- [ ] AC6 `/add-dir`, `/statusline`, `/list-agents`, `/batch`, `/loop` and a workflow's name answer as before in every output format, and `/list-agents` answers in json and stream-json too where AC1 shows that form. Verify: their existing tests pass.
- [ ] AC7 The ledger row of R52 cites the new fixture and tests, and its gap names 29, 30 and 41. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec: the executable with argv and pipes against the mock Provider, whose log shows that nothing was sent.

## Edge cases to pin

- A prompt argument joined with stdin: the joined text belongs to the command's arguments (`join-theme`, `join-color`). A newline or a tab ends the name as a space does (`newline-args`, `tab-args`).
- A run with `--resume`: the command and its answer go into that Session's journal, and the next Turn's request carries both (`resume-theme`, `resume-stickers`).
- No key and no Provider: a command that sends nothing answers without one (`nokey-theme`). `/init` and an unknown name end with `Not logged in · Please run /login` and exit status 1 (`nokey-init`, `nokey-nosuch`).
- With `--disable-slash-commands`, a built-in command still answers that it is not available. `/init` does too, and `/debug` is sent as a name that no command has (`disabled-init`, `disabled-debug`).
- A command's arguments that hold a key stand as `<token>` in the journal, and in the request of an unknown name. The queue record of the journal then has no content. A plain prompt keeps the key (`theme-key-arg-json`, `unknown-key`, `plain-key`).

## Scope

Owns: print/command-dispatch.
Touches shared: the writer of the stream-json records.
Out of scope: the commands that print mode runs (29, 30, 41), skills and custom commands (f10-extensions-and-hooks/20), and the print forms that other open tickets build with their command: `/autocompact` (f07-context-and-memory/25), `/config` (f09-settings-and-policy/24), `/goal` (f05-turns-and-streaming/28), `/fast` (f04-provider-access-and-models/23), `/recap` (f06-sessions-and-history/16), `/skill-doctor` (f10-extensions-and-hooks/24), `/reload-plugins` (f10-extensions-and-hooks/40), `/output-style` (f10-extensions-and-hooks/42) and `/mcp` (f11-peer-and-control-protocols/19). Each of them adds its entry to the table.

## Open questions

None.
