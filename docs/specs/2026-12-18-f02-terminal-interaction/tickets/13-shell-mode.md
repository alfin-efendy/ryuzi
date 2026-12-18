---
id: f02-terminal-interaction/13
type: story
title: "The composer enters shell mode on a leading !"
status: ready-for-agent
blocked_by: [03]
covers: [R67]
areas: [composer/shell-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: The composer enters shell mode on a leading !

## Outcome

In the composer, `!` at the start of the draft enters shell mode, with its own history and Tab completion, Esc restoring a running command as a draft, and Ctrl+B sending it to the background. Demo path: Type `!` at the start of the draft, run `echo bang-one`, then run a long command, press Esc to restore it as a draft, run it again and press Ctrl+B to send it to the background.

## Why

R67 is measured: Ryuzi has no shell mode in the composer. Seven fixtures record the reference's shell mode, and none of them records a Tab completion that completes something or the `respondToBashCommands` setting. The Bash execution the shell mode starts is F08's. Spec: f02-terminal-interaction R67.

## Interfaces

Consumes (exists at this ticket's base):
- The action table of ticket 03, with Esc, Tab, Up, Ctrl+U and Ctrl+B read through the contexts that 03 builds (from 03).
- The Bash tool's execution, its foreground progress, its background move and its end notice: `crates/ryuzi-engine/src/application/tools/bash.rs` (existing), among them `moved`, which writes `Command was manually backgrounded by user with ID: {id}. Output is being written to: {path}.`, and `NOTICE`, which is Ryuzi's own opening prose of a background command's end notice, and `notice`, which builds that notice with its `<task-notification>` block.
- The per-request system reminder and the prompt history file (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's cases that the seven shell-mode fixtures lack are recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures. (a) Tab completion: with the prompt history file already holding the entry `!echo first-cmd`, type `!` and `ec`, press Tab, and record the draft, the drawn cursor and the footer row. (b) `respondToBashCommands`: with `{"respondToBashCommands": false}` in the user settings, run `!echo bang-one` and record the rows, whether any request is sent after the output, and the messages of the request that the next ordinary prompt sends. A recording in which a command runs is taken outside the command sandbox, as run 2 of the existing shell-mode fixtures was. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given the cases of `composer-shell-mode-120x40.json`, `composer-shell-history-120x40.json`, `composer-shell-escape-120x40.json`, `composer-shell-completion-120x40.json`, `composer-shell-background-120x40.json`, `composer-shell-exit-code-120x40.json` and `composer-shell-long-output-120x40.json`, when Ryuzi is driven with the same keys and the same scripted Provider replies, then its frame rows, drawn cursor, history file entries and Provider requests equal the fixtures' `expected` members. The Provider-bound text follows AC3. Verify: a test at the AS2 seam at 120x40, with a command that runs in Ryuzi's own shell.
- [ ] AC3 Given a shell command, then the request that follows holds the blocks `<bash-input>{command}</bash-input>\n` and `<bash-stdout>{stdout}</bash-stdout><bash-stderr>{stderr}</bash-stderr>` character for character as the fixtures record them, CRLF included, because they are functional markers and short results (ADR 0025). Given a command whose output is not followed by a request (Esc stopped it, or `respondToBashCommands` is false), then the request holds before them a block that starts `<local-command-caveat>` and ends `</local-command-caveat>`. The words of that block are Ryuzi's own, as ADR 0025 requires for prose sent to the Provider. The block says that the command below was run directly in Ryuzi, was not sent to the Model as a request, sent its output straight to the user, and is recorded as context for later messages. The block names Ryuzi and does not contain `Claude`. The test compares the tags and these four facts, not the character count. Verify: a test on the Provider requests at the AS2 seam, which fails when a block has another tag, misses a fact, or copies the comparator's sentence.
- [ ] AC4 Given AC1's fixture, when Ryuzi is driven with the same keys, history file and settings, then its frame rows, drawn cursor, history file and Provider requests equal the fixture's. Verify: a test at the AS2 seam at 120x40.
- [ ] AC5 Given a command sent to the background with Ctrl+B, then the result row reads `Command was manually backgrounded by user with ID: {taskId}. Output is being written to:` as in `composer-shell-background-120x40.json`, and the notice that follows the command's end is the one the existing `notice` builds, with `NOTICE` as its opening prose, not a copy of the 1034-character notification of the fixture. Verify: a test at the AS2 seam that compares the rows and checks the notice block's tags `<system-reminder>` and `<task-notification>`, the command, the word `completed` and `exit code 0`.
- [ ] AC6 The ledger row of R67 in `ledger.md` has the state `delivered` with the tests of AC2 to AC5 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The prompt history file and the settings file are also observed at AS4, through the profile after exit. The Provider requests are read from the mock Provider's log. The fixtures are at 120x40 only, so Ryuzi's tests for this ticket run at 120x40.

## Edge cases to pin

- `abc!` stays an ordinary draft, without history entry or request (`composer-shell-mode-120x40.json`, case `cx-bang-leave`).
- `!echo busy-two` typed while a Turn runs is queued as `! echo busy-two`, and its output row `  ⎿  busy-two` comes after the reply `BUSY_DONE` and before `SECOND_DONE`. The fixture's three runs differed in when the queued screen appeared, so the test waits for the row and does not compare its timing.
- A failing command shows its stderr and sends no separate exit status (`composer-shell-exit-code-120x40.json`).

## Scope

Owns: composer/shell-mode.
Touches shared: the composer's draft and its prompt history file, which tickets 06 and 07 also change after 03.
Out of scope: the Bash tool (F08), the `powershell` value of `defaultShell` (it runs the command through the reference's PowerShell tool, which Ryuzi's tool set does not have), and the key rebinding of 05.

## Hints (may be stale)

The reference's shell-mode submit is in `chunk-j7ep6f9q.js` (search `respondToBashCommands`): the caveat message is added before the command's messages when no request follows. The caveat's text is built in `chunk-apeq4vjx.js` (`function A6e`). Both are read to learn the facts. They are not copied. The existing `apps/cli/tests/terminal_composer.rs` and `apps/cli/tests/terminal_waiting.rs` show how a test drives the composer.

## Open questions

None.
