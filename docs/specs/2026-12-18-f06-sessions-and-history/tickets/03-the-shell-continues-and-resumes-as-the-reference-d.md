---
id: f06-sessions-and-history/03
type: story
title: "The shell continues and resumes as the reference does"
status: ready-for-agent
blocked_by: []
covers: [R2, R3, R10]
areas: [sessions/shell-continue-resume]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The shell continues and resumes as the reference does

## Outcome

`ryuzi --model <m> --continue --effort <level>` opens the newest Session on that Model, `--continue` in an untrusted Workspace asks for trust before it reports a missing Session, and the refusal of a second writer comes where the reference reports a Session it cannot resume: after the trust dialog. Demo path: run each launch in a pseudo-console and compare with its fixture.

## Why

The shell ends `--continue` with other launch options in `ryuzi: unsupported invocation`, refuses `--continue` before the trust dialog where the reference asks first, and reads its refusal of a second writer from code only. Spec: f06-sessions-and-history R2, R3, R10.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/resume-hint-reopen-120x40.json` launch 2 (`--model claude-opus-5-5 --continue --effort low`), `tests/fixtures/sessions/refusals-before-trust-120x40.json` (case `rbt-cont-onb`) and `tests/fixtures/sessions/tty-resume-unknown-id-120x40.json`, recorded on the reference build 2.1.337 (existing).
- The test `tty_resume_unknown_id` in `apps/cli/tests/terminal_sessions.rs`, which already compares the unknown-ID variants, trusted and untrusted (existing).
- The writer lock of the journal and the refusal line of ADR 0010 (existing).

Produces (exact, because 08 builds on it):
- `ryuzi --model <model> --continue --effort <level>` in the shell opens the newest Session of the working directory on that Model and effort

## Acceptance criteria

- [ ] AC1 Given a Session in the working directory, when the shell launches with `--model claude-opus-5-5 --continue --effort low`, then the newest Session opens, the rows 6, 8, 12 and 14 of the recording appear after one more prompt, the next request names the Model `claude-opus-5-5` and the effort `low`, and the prompt appends to the same journal. Verify: a test at the shell seam compares launch 2 of `tests/fixtures/sessions/resume-hint-reopen-120x40.json`.
- [ ] AC2 Given an untrusted Workspace with no Session, when the shell launches with `--continue`, then the trust dialog comes first, Enter on `No, exit` exits 1 with the dialog's rows 18 and 19 added and no missing-Session message, and choosing `Yes, I trust this folder` exits 1 with only row 0 `No conversation found to continue`, the trust kept in `.claude.json`. Verify: a test at the shell seam compares the case `rbt-cont-onb` of `tests/fixtures/sessions/refusals-before-trust-120x40.json`.
- [ ] AC3 Given a Session that another live Ryuzi process owns, when the shell launches with `--continue` or `--resume <id>`, then in a trusted Workspace row 0 of the cleared main screen holds the line of ADR 0010 (`Error: Session <id> is open in another Ryuzi process (<pid>). Wait for it to finish, or continue in that process.`), the cursor is visible at row 1 column 0, the exit status is 1, no request is sent and the journal is unchanged. In an untrusted Workspace the trust dialog comes first and the same line follows once the Workspace is trusted. This is the place and the order that the reference gives the unknown-ID line in the `trusted` and `untrusted` variants of `tests/fixtures/sessions/tty-resume-unknown-id-120x40.json`. Verify: a test at the shell seam holds the lock from a second process and compares the rows, cursor and exit status with those two variants, with the line of ADR 0010 in place of the unknown-ID line.
- [ ] AC4 The ledger row of R10 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The rows of R2 and R3 lose the gaps that this ticket closes, and what tickets 25 and 26 close stays there until they are done. The proof of R3 names `apps/cli/tests/terminal_sessions.rs::tty_resume_unknown_id`, which runs in the pseudo-console lane and is `#[ignore]` like every test of that lane. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The tests are in the pseudo-console lane of `apps/cli/tests/terminal_sessions.rs`.

## Edge cases to pin

- The reference records no refusal of a second writer: it appends both (`tests/fixtures/sessions/print-concurrent-writers.json`). The refusal is Ryuzi's own (ADR 0010, owner edit of 2026-12-12), so AC3 compares its place and order with the unknown-ID recording and its text with ADR 0010, not a recording of the refusal.
- Choosing `No, exit` in the trust dialog and Esc in it are not recorded for the unknown-ID launch. They keep the behaviour of the trust dialog.

## Scope

Owns: sessions/shell-continue-resume.
Touches shared: the launch parser (F01) and the trust dialog (F09).
Out of scope: `--resume` with a title or a search text and the refusals of `--continue` for a background Session (25), the keys that drive the pickers and selectors (F02), the records on stdout (F01), launch option combinations with `--continue` that no recording of this family shows, and the other rows of this family.

## Hints (may be stale)

- `apps/cli/src/adapters/input/cli.rs` recognizes a shell launch with a reopen only as `--continue`, `--resume <id>` and an optional `--model <value>`; every other shape ends in `unsupported()`.
- `main` refuses a second writer and a missing `--continue` Session before the console opens. ADR 0010's owner edit says the order follows the recording once it exists, and `tty-resume-unknown-id-120x40.json` is that recording.

## Open questions

None.
