---
id: f06-sessions-and-history/02
type: story
title: "Print journal layouts and torn records match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R1, R9]
areas: [sessions/print-journal]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Print journal layouts and torn records match their fixtures

## Outcome

The project folder of a long workspace path, what a created Session holds, and the reopen of five cut journals equal the recordings, as far as ADR 0010 lets Ryuzi's own journal equal them. Demo path: run print in a workspace whose path is over 200 characters, then reopen five cut journals, and compare each with its fixture.

## Why

The cut project key of a long workspace path (its hash is not the reference's), what a created Session holds and how it is chained, and four of the five torn-record variants are compared by no test. Spec: f06-sessions-and-history R1, R9.

## Interfaces

Consumes (exists at this ticket's base):
- `tests/fixtures/sessions/print-long-project-key.json`, `tests/fixtures/sessions/print-create-record-layouts.json` and `tests/fixtures/sessions/print-torn-record-variants.json`, recorded on the reference build 2.1.337 (existing).
- `project_key` in `crates/ryuzi-engine/src/adapters/output/journal.rs`, which hashes the whole path with FNV-1a today (existing).
- `print_creates_one_session_named_by_its_id` and `print_reopens_a_torn_last_record_as_the_comparator_does` in `apps/cli/tests/sessions.rs` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a working directory whose path is 210 characters, when print creates a Session, then the project folder name is the first 200 characters of the path with every character outside `A-Z`, `a-z` and `0-9` replaced by `-`, then `-`, then `Math.abs(h).toString(36)`. Here `h` is the 32-bit wrapping value of `h = 31 * h + code unit`, taken from `h = 0` over the UTF-16 code units of the whole unreplaced path (chunk-s76dz0sg.js `g` and `xj`, chunk-jfzsk0qj.js `Voe`). The journal `<session id>.jsonl` is in that folder, and its first record keeps the full path in `cwd`. Verify: a test at the executable seam compares `tests/fixtures/sessions/print-long-project-key.json` for the folder name's length (207), its prefix and its hyphen, and computes the suffix from the formula, because the fixture replaces it by `{hash}`.
- [ ] AC2 Given a character outside the Basic Multilingual Plane in the path, when the key is made, then that character gives two `-` and counts as two toward the 200, as it does for the reference, which works on UTF-16 code units. Verify: a unit test of `project_key`.
- [ ] AC3 Given print runs of one prompt in a short path and in the long path, when each Session is created, then every record names the Session, the records with a `uuid` form one chain whose first parent is none, the prompt comes first and the reply is its child. Verify: a test at the executable seam compares the invariants of `tests/fixtures/sessions/print-create-record-layouts.json` (its `ancestry`, `identity` and the `lastPrompt` text), not its record kinds. The records the reference keeps for itself (`api-request-route`, `atis-latch`, `api-request-shape`, `api-request-blob`, its retry `system` records and its attachments) are not copied (ADR 0010, spec Constraints).
- [ ] AC4 Given a journal cut as each of the five variants of `tests/fixtures/sessions/print-torn-record-variants.json`, when `--resume <id> -p` reopens it, then the exit status is 0, stderr is empty, the result is the answer, and the request holds what the variant's `requestMessages` lists. The cut record's content is in no request. A prompt left without a reply is followed by the synthetic reply `No response requested.`. A cut tool result is replaced by the unknown-outcome result (`is_error` true, text starting `[Tool call interrupted:`) and then that synthetic reply. The new prompt comes last. Verify: a test at the executable seam compares the fixture's request histories for message roles and block kinds, the functional texts above verbatim, and the rest by the facts they carry (ADR 0025).
- [ ] AC5 Given the same five journals, then the journal keeps the cut bytes, an LF ends them, the records appended after are whole, and the Session ID is unchanged. The variants map to Ryuzi's journal as follows. `torn-user` cuts the last user record. `torn-attachment` cuts a record that holds no conversation text, after a prompt that has no reply. `torn-result` cuts the tool-result record of a call. `torn-crlf` ends every line with CR LF. `torn-bom` starts with a UTF-8 byte order mark. For the last two, the whole history is read and the new prompt follows the last whole record. Verify: a test at the executable seam compares each journal by what it holds and by its chain, not by the reference's record kinds.
- [ ] AC6 The ledger row of R9 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R1 loses the two gaps that this ticket closes. Its gap of a journal that another program locks stays until ticket 24 is done. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider. AC2 is a unit test of `project_key`.

## Edge cases to pin

- A path of exactly 200 sanitized characters has no hash and no `-` suffix. One of 201 has both.
- Two long paths that differ only after the 200th character get two different folders.
- The prose the requests carry (reminder, environment and system text, and their lengths in the fixtures) is not compared: it is Ryuzi's own wording (ADR 0025).
- The 35- and 37-record layouts of `print-create-record-layouts.json` hold the reference's own timeout retries, which reached no request at the mock. Nothing is compared for them beyond AC3.

## Scope

Owns: sessions/print-journal.
Touches shared: the journal writer and reader, and `project_key`, which the shell's Session store also uses.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Hints (may be stale)

- `project_key` is the one place where Ryuzi's key differs from the reference's: its comment says the reference's hash was not read. A journal that an earlier build wrote under a long key with the FNV-1a suffix is not found under the new name.

## Open questions

None.
