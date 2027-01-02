---
id: f06-sessions-and-history/09
type: story
title: "Name a Session with --name, /rename and /clear <name>"
status: ready-for-agent
blocked_by: []
covers: [R17, R18]
areas: [sessions/names]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Name a Session with --name, /rename and /clear <name>

## Outcome

The shell names a Session by `--name`, by `/rename [name]` (alias `/name`) and by `/clear [name]` (aliases `/reset` and `/new`), and shows the name in the prompt box, the picker and the terminal title. Demo path: launch with `-n x`, run `/rename y`, then `/clear z`, and compare with the recordings.

## Why

`--name` in the shell is not accepted, `/name` and the named `/clear` are not built, bare `/rename` after a conversation prints a usage line where the reference generates a name, and no test compares the terminal title of a rename. `/rename <name>` itself is built and compared. R18 deviates by ADR 0027. Spec: f06-sessions-and-history R17, R18.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/picker-search-and-rename-120x40.json` (the `/rename PICK_MANUAL` rows, the prompt box and the request that carries the rename) and `tests/fixtures/sessions/print-title-and-persistence.json` (`--name` in print mode), recorded on the reference build 2.1.337 (existing).
- The `rename` method of `apps/cli/src/adapters/input/tui/conversation.rs`, which writes the `Record::Title` record, sets `session_title` and answers `Session renamed to: <name>`, and the tests `argument_commands_bare_rename` and `picker_search_and_rename` (existing).
- The terminal title writer in `apps/cli/src/adapters/input/tui/shell.rs`, which writes `✳ <session title>` whenever `session_title` changes (existing).
- `Outgoing::helper_for(role, prompt)` in `crates/ryuzi-engine/src/application/chat.rs` (existing).

Produces (exact, because 08 builds on it):
- `ryuzi --name <name>` in the shell names the new Session, and `--name` also names the fork of `--resume <id> --fork-session`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/sessions/session-names-120x40.json and tests/fixtures/sessions/clear-with-name-120x40.json hold `--name`, `/rename`, `/name`, bare `/rename`, `/clear`, `/reset` and `/new` with and without a name, and `--resume` with `--fork-session` and `--name`, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC2 Given `--name <name>` on a fresh launch, and given `--resume <id> --fork-session --name <name>`, when the shell opens and a prompt is sent, then the prompt box, the picker row and the terminal title show the name as the recording shows, and the exit hint omits `--name` and `--fork-session`. Verify: a test at the shell seam compares tests/fixtures/sessions/session-names-120x40.json.
- [ ] AC3 Given `/rename <name>` or `/name <name>`, when it runs, then the result row `Session renamed to: <name>`, the prompt box, the picker row and the terminal title `✳ <name>` equal the recording, with `terminalTitleFromRename` unset. Verify: a test at the shell seam compares tests/fixtures/sessions/session-names-120x40.json.
- [ ] AC4 Given a Session with one answered Turn, when bare `/rename` runs, then the outcome is the recording's: the name it generates through a helper request to the Active Model's Provider (ADR 0007 allows it, because the command asks for it), the row `Session renamed to: <generated name>`, or `Couldn't generate a name: no conversation yet. Usage: /rename <name>` when the helper reply is no JSON `{"name": ...}` or the request is refused (cases `bare-good`, `bare-plain-text`, `bare-error`). Given a Session without a Turn, then the row is `Couldn't generate a name: no conversation yet. Usage: /rename <name>`, as `argument_commands_bare_rename` pins it. Verify: a test at the shell seam compares tests/fixtures/sessions/session-names-120x40.json. The helper request's wording is Ryuzi's own (ADR 0025), and the name's JSON or text reply shape is compared.
- [ ] AC5 Given `/clear <name>`, `/reset <name>` or `/new <name>`, when it runs, then the Session that is left behind has the name and is listed under it by `/resume`, the rest of its journal is unchanged, and the grid equals the recording. Given `/clear` without a name in a Session that `/rename` named, then the new Session keeps that name. The recording confirms both (cases `clear-name`, `clear-after-rename`). The new transcript shows `/clear <name>` for all three commands (cases `reset-name`, `new-name`). The next request holds nothing of the old Session and, unlike the recording, none of the `/clear` records (ADR 0027, ADR 0013). Verify: a test at the shell seam compares tests/fixtures/sessions/clear-with-name-120x40.json with that one difference.
- [ ] AC6 The ledger row of R18 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R17 loses the gap of `--name`, and a name that a long journal hides stays there until ticket 26 is done. The mention of `terminalTitleFromRename` in R17's earlier gap is dropped, because f02/R32 owns that setting. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Edge cases to pin

- When another live Session on the machine already holds the name, the reference gives this Session a changed name and shows a notice (chunk-cve7j00x.js, outcome `yielded`). Two live Sessions are not recorded, and no test compares this.
- In the composer the first Enter takes invisible characters out of the command, and the second Enter submits it. `/rename` with nothing else left then acts as bare `/rename` (case `rename-invisible-only`). An invisible or empty `--name` is ignored (cases `name-flag-invisible`, `name-flag-empty`). The recording does not reach `That name is empty once invisible characters are removed. Usage: /rename <name>` (chunk-cve7j00x.js).
- `/name <name>` shows as `/rename <name>` in the transcript (case `name-alias`).
- A generated name is taken as the reply gives it, also with capitals and spaces (case `bare-odd-name`).
- `/clear` without a name also keeps a name that `--name` gave (case `clear-after-name-flag`).
- `--resume <id> --fork-session` without `--name` gives the fork the name of the source (case `fork-without-name`). `--resume <id> --name <name>` renames the resumed Session (case `resume-with-name`).
- A name that a stored Session has is accepted unchanged, and the picker lists both (cases `rename-taken-by-stored`, `clear-name-twice`).
- `/rename` writes a `custom-title` and an `agent-name` record. `/clear <name>` writes only a `custom-title` record in the Session that is left (case `clear-name`).
- A `/rename` beside an AI title is not recorded (the AI title is 05's).

## Scope

Owns: sessions/names.
Touches shared: the terminal title writer (F02), the launch parser (F01).
Out of scope: the setting `terminalTitleFromRename` and the title variable, which are f02/R32's (ticket 34 of f02-terminal-interaction records and builds them), the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
