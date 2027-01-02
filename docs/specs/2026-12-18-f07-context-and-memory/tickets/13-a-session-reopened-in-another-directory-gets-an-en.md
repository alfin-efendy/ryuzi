---
id: f07-context-and-memory/13
type: story
title: "A Session reopened in another directory gets an environment update"
status: ready-for-agent
blocked_by: []
covers: [R22, R50]
areas: [context/environment-update]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: A Session reopened in another directory gets an environment update

## Outcome

A Session reopened in another working directory keeps its first environment message and appends an environment update that names the new directory and the old one, and `/cd <path>` moves a running Session to another directory. Demo path: resume a print Session from another directory and read the first request, then run `/cd` in the shell with a child folder.

## Why

Ryuzi sends no environment update on a reopen (ADR 0048), though the recording exists, and `/cd` is listed but runs nothing. Spec: f07-context-and-memory R22, R50.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The trust dialog of the shell and the settings reader (existing; F09).
Produces (exact, because 43 builds on it):
- `/cd <path>` moves a running Session and its next request carries the environment update

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/sessions/print-reopen-environment-update.json`, case `envmove`, when the Session of step 1 is resumed from another working directory, then the request keeps the Session's first environment message, which names the first directory, and ends with the update as recorded: a system-role message of one text block that carries the cache marker, with the new prompt's user message before it as a plain string. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given the same case, when the Session is resumed again from the same directory, and when it is continued with `-c`, then no new update is sent, the earlier update stays after its prompt as a plain string, and the cache marker is on the new last message. Verify: the same test.
- [ ] AC3 Given the same case, when the Session is resumed back in the first directory, then a second update names that directory and the latest recorded one, `(was <the second directory>)`, and the first update stays where it was. Verify: the same test.
- [ ] AC4 Given case `envfields` of the same fixture, when its steps 2 to 5 run, then the update lines are as recorded. Step 2 adds `Additional working directories added:` for the `--add-dir` folder. Step 3 adds `Additional working directories removed:` for a resume without it. Step 4 adds the primary-directory line and `Is a git repository: true (was false)` for a resume from a git repository. Step 5 adds no update after a branch switch. Verify: the same test.
- [ ] AC5 Given the steps of AC1 to AC4, when the Session's journal is read after each step, then it holds a record of the Session's environment at creation and one record for each update sent, in a Ryuzi record kind (ADR 0048, ADR 0010 part 4). Verify: the same test reads the journal.
- [ ] AC6 The ledger row of R22 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [x] AC7 The behaviour of the reference is recorded: tests/fixtures/context/cd-command-120x40.json holds `/cd` refused, to a child folder, to an untrusted and a trusted sibling folder, with quoted paths, during a Turn and in print mode, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC8 Given that fixture, when Ryuzi runs the same cases, then the rows equal the recording after the folder names are substituted: `Usage: /cd <path>`, `Couldn't find a directory at <path>.`, `<path> isn't a directory. Did you mean <parent>?`, `Already in <folder>.`, `Moved to <folder>`, and `Staying in <folder>` after Esc or `No, stay put`, where `<folder>` is the full absolute path. The request after case (e) carries what the recording shows, and the trust dialog of case (f) is the dialog of the recording. Verify: a test at the shell seam (AS2) compares the fixture.
- [ ] AC9 The ledger row of R50 in `ledger.md` names the new test as proof and has the state `partial`, with a gap that names what the tickets 43 and 48 build: the instructions and permission rules of the new folder and the `Cd` rule (43), and its hooks, skills, commands, agents and tool servers (48). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The update text is a short functional message that ADR 0048 keeps in the comparator's wording. AC7 and AC8 run at AS2 on conhost at 120x40 (ADR 0001). The recording of `/cd` is made through the harness's interactive cases, in which a folder inside the workspace is trusted and a sibling folder is not. The existing tests of the area stay as guards.

## Edge cases to pin

- The dialog of an untrusted folder starts with `Moving to a new directory:` and preselects `No, stay put`. Enter there and Esc both stay. A digit does nothing (cases `outside-default`, `outside-esc`, `outside-digit`).
- `Yes, move here` records the folder as trusted, and a later `/cd` to it asks nothing (cases `outside-yes`, `outside-trust-kept`, `outside-trusted`). A folder with permission rules or hooks is listed in the dialog (case `outside-with-settings`).
- A move adds three user blocks to the next request: the command, `Moved to <folder>`, and a `<system-reminder>` that says the working directory changed. The reminder is prose, so Ryuzi words it (ADR 0025). The environment update follows the prompt (case `child`).
- A refused or cancelled `/cd` also reaches the next request, as a local-command caveat, the command and its output (cases `refusals`, `outside-esc`).
- Before the first prompt no update is sent, and the environment block names the new folder. A move away and back with no prompt between sends no update (cases `child-before-prompt`, `child-twice-no-prompt`).
- A space in the path needs no quotes, and `~` is the home folder (cases `space-unquoted`, `tilde`). The reference removes a pair of single or double quotes around the path (cases `single-quoted`, `space-quoted`). Ryuzi does that with f03-command-and-mention-discovery/19, as Scope says, so these two cases are compared here only when 19 is done first.
- `/cd` typed during a Turn is queued and runs after it (case `queued`).
- In print mode the result is `/cd isn't available in this environment.` with exit status 0 and no request (case `print`).
- While `/cd ` is typed the shell offers folders, and Tab completes the selected one as an absolute path (cases `tab-completion`, `argument-menu`).

## Scope

Owns: context/environment-update.
Touches shared: none.
Out of scope: how a Session is stored beyond the environment records (F06), and what the new folder's settings and files change (43, 48). Until 43 is done a moved Session keeps the old folder's rules, so 13 and 43 belong in one release. A quoted or dragged-in path is one change for `/add-dir`, `/cd` and `/export`, which f03-command-and-mention-discovery/19 builds as one function. Where that ticket is done first, `/cd` reads its argument with it. Otherwise quotes are part of the path, and 19 changes `/cd` as well.

## Hints (may be stale)

The update builder is shared with 14; the existing tests are in `apps/cli/tests/context.rs`. The comparator's `/cd` also moves the Session's transcript and re-resolves the settings of the new folder.

## Open questions

None.
