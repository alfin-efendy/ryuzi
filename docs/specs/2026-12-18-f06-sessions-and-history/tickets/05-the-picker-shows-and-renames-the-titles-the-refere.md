---
id: f06-sessions-and-history/05
type: story
title: "The picker shows and renames the titles the reference shows"
status: in-progress
blocked_by: []
covers: [R4, R16]
areas: [sessions/picker-titles]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: The picker shows and renames the titles the reference shows

## Outcome

After a submitted prompt in the shell, the Session gets an AI title from a helper request. A reply that is valid JSON with a title is stored, shown as the terminal title and as the picker's name for the Session, and matched by print `--resume "<title>"`. Demo path: submit a prompt with a helper reply of `{"title": "Alpha JSON title"}`, open `--resume`, and compare with `tests/fixtures/sessions/title-reply-json-120x40.json`.

## Why

The picker, its rename and its two title sources are delivered and compared (R4 is `delivered` in the ledger). What is missing for R16 is the helper request itself: Ryuzi's journal reader knows the `ai-title` record, but nothing writes it and no title request is sent. R16 deviates by ADR 0007. Spec: f06-sessions-and-history R4, R16.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/title-reply-json-120x40.json`, `tests/fixtures/sessions/picker-title-sources-120x40.json`, `tests/fixtures/sessions/picker-search-and-rename-120x40.json` and the title rows of `tests/fixtures/sessions/resume-picker-and-continue-120x40.json`, recorded on the reference build 2.1.337 (existing).
- The tests `picker_title_sources` and `picker_search_and_rename` in `apps/cli/src/adapters/input/tui/tests/session_recordings.rs`, which compare the picker (existing).
- `Outgoing::helper_for(role, prompt)` in `crates/ryuzi-engine/src/application/chat.rs`, which sends a helper request to the Provider that handles the Turn, with the Model that `Anthropic::fetch_model` reads from `ANTHROPIC_SMALL_FAST_MODEL` or `ANTHROPIC_DEFAULT_HAIKU_MODEL`, and with the Active Model on any other Provider (existing).
- The reader of the `ai-title` record (`aiTitle`) in `crates/ryuzi-engine/src/adapters/output/journal.rs` and the terminal title writer that follows `session_title` in `apps/cli/src/adapters/input/tui/shell.rs` (existing).

Produces (exact, because 06 builds on it):
- A title request after each submitted prompt of a Session that a shell launch created, through `Outgoing::helper_for`, to the Active Model's Provider

## Acceptance criteria

- [x] AC1 Given a shell launch that creates a Session, a helper reply of `{"title": "Alpha JSON title"}` and the prompt `Alpha topic.`, when the main reply is drawn, then exactly one helper request without tools has gone to the Active Model's Provider with its configured helper Model (ADR 0007), the journal holds at least one `ai-title` record with `aiTitle` `Alpha JSON title` and none with another value, the terminal title is `✳ Alpha JSON title`, and no transcript row and no exit-hint row shows the title. Verify: a test at the shell seam compares launch 1 of `tests/fixtures/sessions/title-reply-json-120x40.json` for the rows, the terminal title, the main screen after exit and the requests' count and order. The number of `ai-title` records is a race in the recording and is not compared.
- [x] AC2 Given that Session, when `--resume` opens the picker, then its row is named `Alpha JSON title` in place of the last prompt, and when `--resume "Alpha JSON title" -p <prompt>` runs, then it resumes that Session. Verify: a test at the shell seam compares launch 2 of the fixture, and a test at the executable seam compares its launch 3.
- [x] AC3 Given a helper reply that is plain text (`ok`), when the first prompt is submitted, then no `ai-title` record is written, the terminal title stays `✳ <product name>`, and the picker names the Session by its last prompt. Verify: a test at the shell seam compares the title rows of `tests/fixtures/sessions/resume-picker-and-continue-120x40.json` (launches 1 and 2: the plain-text reply stored no title).
- [x] AC4 Given a Session that the launch created, when each prompt is submitted, then one helper request follows each prompt. Given a Session opened by `--resume`, `--continue`, a fork or the picker, then its prompts send none, and after `/clear` the first prompt of the new Session sends one. No helper request goes out before a submitted prompt, or to a Provider other than the Active Model's. Verify: a test at the shell seam counts the helper requests in the scenarios of `tests/fixtures/sessions/resume-picker-and-continue-120x40.json`, `tests/fixtures/sessions/interactive-forks-and-ids-120x40.json` and `tests/fixtures/sessions/clear-and-export-120x40.json`.
- [x] AC5 The ledger rows of R4, R16 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The mock answers the helper request and the main request separately.

## Edge cases to pin

- The wording of the helper request is Ryuzi's own (ADR 0025). The recording's prompt (`<session>` ... `</session>` and its instruction text) is not compared. The reply shape `{"title": "<string>"}` is the contract and is compared.
- The recording's print turn ends its request with a notice about the shell's deferred tools. It is 06's, not compared here.
- A reply that is JSON without a `title` member, a title reply slower than the first user record, and `/rename` beside an AI title are not recorded. No test compares them.

## Scope

Owns: sessions/picker-titles.
Touches shared: the helper request path (F05).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01), the print reopen of a shell Session (06) and the other rows of this family.

## Open questions

None.
