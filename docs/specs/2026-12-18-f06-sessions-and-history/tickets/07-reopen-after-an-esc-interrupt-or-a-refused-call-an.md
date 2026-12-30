---
id: f06-sessions-and-history/07
type: story
title: "Reopen after an Esc interrupt or a refused call, and keep a refused prompt"
status: ready-for-agent
blocked_by: []
covers: [R12, R14]
areas: [sessions/reopen-recovery]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: Reopen after an Esc interrupt or a refused call, and keep a refused prompt

## Outcome

A Session reopened after an Esc interrupt, a refused call or a refused prompt sends the history the reference sends. Demo path: run each case, reopen it, and compare with the fixtures.

## Why

The reopen after a refused call is compared by no test, no test through real `--continue` and `--resume` launches reopens the Esc case, and Ryuzi keeps no refused prompt in the Session (ADR 0010, part 2 says it stays as a failed Turn). Spec: f06-sessions-and-history R12, R14.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/tty-reopen-refused-call-120x40.json`, `tests/fixtures/sessions/esc-interrupt-resume-120x40.json`, `tests/fixtures/sessions/print-first-without-key.json`, `tests/fixtures/sessions/print-resume-without-key.json` and `tests/fixtures/sessions/tty-first-without-key-120x40.json`, recorded on the reference build 2.1.337 (existing).
- The tests `a_reopened_esc_interrupted_call_is_shown_as_live_and_closed_once` (`apps/cli/src/adapters/input/tui/tests.rs`) and `a_turn_left_without_a_reply_is_closed_once` (`crates/ryuzi-engine/src/domain/journal.rs`) (existing).
- The test `print_without_access_is_not_logged_in_whatever_the_reopened_route` in `apps/cli/tests/sessions.rs`, which today pins the journal as unchanged by a refused prompt (existing).
- The row `Not logged in · Please run /login` (`NOT_LOGGED_IN` in `apps/cli/src/adapters/input/selection.rs`) (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a Bash call refused with No at its prompt under `--permission-mode default`, when the Session is reopened with `--continue` and with `--resume <id>`, then each reopen draws the three rows `Did not run 1 call`, `⎿  $ mkdir marker` and `⎿  Interrupted · What should <product name> do instead?` unchanged from the live Turn, with no row for the synthetic reply. Rows 35 and 39 are timed from each launch's first frame. Verify: a test at the shell seam compares `tests/fixtures/sessions/tty-reopen-refused-call-120x40.json`.
- [ ] AC2 Given the same reopen, when the next prompt is sent, then the request holds the call's `tool_use`, then one user message with the refusal `tool_result` (`is_error` true) and a text block `[Request interrupted by user for tool use]` without an LF, then the synthetic assistant text `No response requested.`, and the new prompt last as its own user message. A second reopen sends the synthetic reply once. Verify: a test at the shell seam compares the fixture's request histories for the roles, the block kinds and these texts verbatim. The refusal's text and the rest of the request's prose are compared by the facts they carry (ADR 0025).
- [ ] AC3 Given a Turn interrupted with Esc during a held stream and a Turn interrupted with Esc during a Bash call, when the Session is reopened by launching `--continue` and by launching `--resume <id>`, then both interruptions are drawn as they were drawn live, and the first reopened prompt sends: the partial reply `Held`, the marker `[Request interrupted by user]` merged as the fixture shows, the rejected tool result with `[Request interrupted by user for tool use]` in one user message, and one synthetic `No response requested.`, which the journal stores once. Verify: a test at the shell seam compares `tests/fixtures/sessions/esc-interrupt-resume-120x40.json` (launches 2 and 3) for the grid, and the request histories as in AC2.
- [ ] AC4 Given a prompt refused before transport (no Provider sign-in), when the next request is answered, then it holds the refused prompts and the new prompt as text blocks of one user message, each refused prompt's block ending with an LF and the new prompt's block without one, and no refusal text and no synthetic reply. Given a launch whose only prompt was refused, then it keeps a journal, exits 0 with the resume hint, and a later `--continue` redraws the prompt with the row `Not logged in · Please run /login` and sends the history as above. Verify: tests at the executable seam compare `tests/fixtures/sessions/print-first-without-key.json` and `tests/fixtures/sessions/print-resume-without-key.json`, and a test at the shell seam compares `tests/fixtures/sessions/tty-first-without-key-120x40.json`. The print refusals keep exit 1, an empty stderr and the JSON `is_error` true with `api_error` `no_credential`, as the test named above pins them today.
- [ ] AC5 The test `print_without_access_is_not_logged_in_whatever_the_reopened_route` is changed to pin the kept refused prompt in place of the unchanged journal, and the ledger rows of R12, R14 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The print cases of AC4 are at AS1 (argv, pipes and a fresh profile). The tests are in the pseudo-console lane of `apps/cli/tests/terminal_sessions.rs`.

## Edge cases to pin

- In the live Esc Turn the marker ends with an LF and the next prompt joins that user message; in the refusal's request the marker has no LF (`tests/fixtures/authorization/bash-prompt-deny-120x40.json` and the fixture of AC1).
- Refusing several calls in one Turn, `Tab to amend` and a print reopen of the refused call are not recorded. No test compares them.
- The prose that the requests carry (the reminder and environment text, their lengths) is not compared (ADR 0025).

## Scope

Owns: sessions/reopen-recovery.
Touches shared: the journal (ticket 02) and the no-key refusal (F04).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
