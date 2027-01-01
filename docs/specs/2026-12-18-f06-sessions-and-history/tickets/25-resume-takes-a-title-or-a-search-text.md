---
id: f06-sessions-and-history/25
type: story
title: "--resume and /resume take a title or a search text"
status: ready-for-agent
blocked_by: []
covers: [R2, R3, R4]
areas: [sessions/resume-by-text]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: --resume and /resume take a title or a search text

## Outcome

In the shell, `ryuzi --resume <text>` opens the one Session with that title, or else the picker with the text in its search box. `/resume <text>` says when it finds none or several. `--continue` says why it does not open a Session that runs in the background. Demo path: name a Session, leave, run `ryuzi --resume "<name>"`, then `ryuzi --resume "<part of the name>"`.

## Why

R3 promises a reopen "by ID or by title". In the shell every value that is not an ID ends in `ryuzi: unsupported invocation`, and no recording of the shell holds another value. Spec: f06-sessions-and-history R2, R3, R4.

Static reading of the reference, which the recordings confirm or correct:

- `--resume <text>` looks for Sessions whose title equals the text. With exactly one it opens that one. Otherwise it opens the picker with the text as the search (chunk-sk23fbq3.js, `initialSearchQuery`).
- `/resume <value>` answers `Session <value> was not found.` or `Found <n> sessions matching <value>. Run /resume to pick one.` (chunk-nba0gj6y.js). Ryuzi prints `No conversation found with session title: <value>`, which is in no module of the reference.
- `--continue` with a newest Session that runs in the background prints a line that starts `Your most recent conversation is running in the background (session <id>).` and names the command that attaches to it and `--resume` (chunk-mq4kdwa6.js). When only a Session that another Session started is left, the line starts `Skipped a session that another Claude Code session started.` and names `--resume <id>` (chunk-apeq4vjx.js).

## Interfaces

Consumes (exists at this ticket's base):
- The search by title and the picker with a search text that a background copy uses, `--bg --resume <title>` (existing, ADR 0089).
- The session picker and its search box (existing).
- The list of background Sessions and their state (existing, F12).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358, the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` and four seeded Sessions of which two have the same title, when the cases below run, then they are recorded as tests/fixtures/sessions/resume-by-text-120x40.json and tests/fixtures/sessions/continue-background-session.json. The cases are (a) the shell launched with `--resume` and a whole title, a part of a title, the title that two Sessions have, and a text that nothing matches; (b) `/resume` in a running shell with the same four values and with an unknown UUID; (c) `--continue` in the shell and with `-p`, while the newest Session runs in the background, and when only a Session that another Session started is left. A case that the harness cannot reach is named in the fixture's coverage and follows the static reading. Verify: manual: the fixtures exist, name the build, and `make docs-check` accepts them.
- [ ] AC2 Given one Session with the title, when the shell starts with `--resume <title>`, then that Session opens as `--resume <id>` opens it, and the next prompt appends to its journal. Verify: a test at the shell seam compares case (a).
- [ ] AC3 Given a text that is no title or the title of two Sessions, when the shell starts with `--resume <text>`, then the picker opens with the text in its search box and the rows of the recording. Esc prints `Resume cancelled` and ends as recorded. Verify: a test at the shell seam compares case (a).
- [ ] AC4 Given a running shell, when `/resume <value>` names no Session or several, then the row is the recorded one and the current Session goes on. When it names one, that Session opens. When the one it names runs in the background, the shell does what the recording shows. Verify: a test at the shell seam compares case (b).
- [ ] AC5 Given case (c), when `--continue` runs, then the line, its stream and the exit status equal the recording, with `ryuzi` in place of the reference's command (ADR 0003), and no request is sent. Verify: a test at the shell seam and one at the executable seam compare the fixture.
- [ ] AC6 Given the new tests, when the ledger is updated, then the gaps of R2, R3 and R4 in `ledger.md` no longer name these cases and their proof names the tests. Verify: `make docs-index` and `make docs-check` pass, and the three rows are read.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The print case runs at AS1.

## Edge cases to pin

- The title is compared whole and by the same rule as in print mode, where `print_resumes_a_session_by_its_whole_title_in_the_project` pins it.
- In an untrusted Workspace the trust dialog comes first, as 03 pins it for an unknown ID.
- The third refusal of `--continue`, for an archived Session, needs the archive, which the reference has only behind a vendor flag that is off by default. It is not built.

## Scope

Owns: sessions/resume-by-text.
Touches shared: the launch parser (F01) and the picker.
Out of scope: `--continue` with other launch options and the second writer (03), the print messages (existing), a prompt argument after `--resume <id>` in the shell (f01-cli-and-print/38), and the picker's keys (F02).

## Hints (may be stale)

`apps/cli/src/main.rs` refuses a `--resume` value that is no UUID, except for a background copy. That branch already opens the picker with a search text.

## Open questions

None.
