---
id: f06-sessions-and-history/17
type: story
title: "Worker restart variables and the cache warm-up on reopen"
status: draft
blocked_by: []
covers: [R32, R34]
areas: [sessions/reopen-restart]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: Worker restart variables and the cache warm-up on reopen

## Outcome

A Session whose worker was restarted resumes its interrupted Turn as the resume variables direct, and `--reply-on-resume` queries at once when the loaded transcript ends in a user message. A reopen warms the Provider's prompt cache unless `RYUZI_RESUME_CACHE_WARM` is false. Demo path: reopen an interrupted Session with each variable set and compare the requests with the fixtures.

## Why

Nothing records a worker restart or the cache warm-up request. Ryuzi reads none of the resume variables, sends no warm-up and only parses `--reply-on-resume`. F12's supervisor starts the restart. Spec: f06-sessions-and-history R32, R34.

By ADR 0004 each `CLAUDE_CODE_RESUME_<X>` below is `RYUZI_RESUME_<X>` in Ryuzi. A recording sets the reference's name and a Ryuzi test sets Ryuzi's. R32 owns nine variables (research/surface.md): `RESUME_INTERRUPTED_TURN`, `RESUME_PROMPT`, `RESUME_REASON`, `RESUME_INTERRUPTED_TURN_MAX_AGE_MS`, `RESUME_SHOWS_CUT_OFF_CALLS`, `RESUME_FILES_KEPT`, `RESUME_SOURCE_ALIVE`, `RESUME_TOLERATES_CONTEXT_APPENDS` and `RESUME_TOLERATES_CONTEXT_SEEDS`.

Static reading of the reference for R32, which the recordings confirm or correct (chunk-apeq4vjx.js offset 2222213 and 2230180, chunk-jweyq8hm.js offset 75053):

- With `RESUME_INTERRUPTED_TURN` set, a reopen of a Session whose last Turn was interrupted continues that Turn. The prompt it sends is `RESUME_PROMPT` when set, and the reference's own default prose otherwise. Ryuzi's default is its own wording of the same instruction (ADR 0025, ADR 0079). A `RESUME_PROMPT` value is the user's text and is sent as given.
- `RESUME_REASON` names the reason of the resume. It counts only when it matches `^[a-z_]{1,64}$`, and the default is `interrupted_turn`.
- `RESUME_INTERRUPTED_TURN_MAX_AGE_MS` bounds how old the interrupted Turn may be. `0` means no bound, a positive number is that many milliseconds, and any other value means 3600000.
- `RESUME_SHOWS_CUT_OFF_CALLS`, `RESUME_FILES_KEPT`, `RESUME_SOURCE_ALIVE`, `RESUME_TOLERATES_CONTEXT_APPENDS` and `RESUME_TOLERATES_CONTEXT_SEEDS` change what the reopen reports about calls that were cut off, whether the files the Session read stay known, how the new Session is derived from a source that is still running, and whether context records that were appended after the interruption, or a transcript that holds only seeded context, still count as an interrupted Turn.
- `--reply-on-resume` queries at once when the loaded transcript ends in a user message (chunk-ht86dyvc.js, hidden option).

Static reading for R34: the reference's warm-up is gated by the vendor's flags `tengu_noble_dove` (entrypoints, minimum rest of 1800000 ms, minimum context of 10000 tokens) and `tengu_groovy_cook`, and by a first-party route (chunk-jweyq8hm.js offset 603070, chunk-apeq4vjx.js offset 342735). `CLAUDE_CODE_RESUME_CACHE_WARM` set to `false` only turns it off. A flag that is off by default and that no local option, variable or setting turns on is the case of R31, which product-parity/D46 withdrew. See Open questions.

## Interfaces

Consumes (exists at this ticket's base):
- The hidden option `--reply-on-resume`, which Ryuzi parses and ignores (existing).
- The reopen of a Session whose last Turn was interrupted or killed, with its synthetic result and reply (existing, R8 and R12).
- The consent check before a request that carries history (existing, ADR 0075).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's resume variables and `--reply-on-resume` are recorded as tests/fixtures/sessions/print-resume-interrupted-turn.json and tests/fixtures/sessions/resume-interrupted-turn-120x40.json. The cases reopen a Session whose journal is seeded to end in each of three interrupted forms (a reply cut off, a tool call without a result, a user message without a reply), in print mode and in the shell, with no variable, with `RESUME_INTERRUPTED_TURN` alone, with it and `RESUME_PROMPT`, with it and `RESUME_REASON` valid and invalid, with it and `RESUME_INTERRUPTED_TURN_MAX_AGE_MS` set to `0`, `60000` and `abc` on journals aged 30 minutes and 2 hours, and with each of the other four variables beside it. The `--reply-on-resume` cases end in a user message and in an assistant message. Verify: manual: the fixtures exist and `make docs-check` accepts them, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each case of AC1, when the Session reopens with the variables of the case, then the number of requests, the messages each carries (roles, tool results and the last user message) and the Session journal equal the fixtures. The default resume instruction is compared by the facts it carries (that the interrupted Turn goes on, and the reason), not by its words. A request that carries history passes the consent check of ADR 0075 first. Verify: a test at the executable seam compares the fixtures, with Ryuzi's variables set.
- [ ] AC3 Given a reopen, when `RYUZI_RESUME_CACHE_WARM` is unset and when it is `false`, then the warm-up request is sent and not sent as the recording records. Verify: a test at the executable seam compares the fixtures. It waits for the answer to Open question 1, and AC1 gains the warm-up cases only if that answer keeps R34.
- [ ] AC4 The ledger rows of R32 and R34 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider. The shell cases run at AS2.

## Scope

Owns: sessions/reopen-restart.
Touches shared: the request builder (F05) and the supervisor of F12, which sets these variables for a restarted worker.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01), the remote worker's transcript loading (R33, deferred) and the other rows of this family.

## Open questions

- 1. Does R34 stay a requirement? The reference's warm-up needs the vendor's flags, which no local option turns on, so the harness cannot record it. It is also a model request before any submitted prompt, which ADR 0007 rules out, and it would send history before a new prompt releases the first-transfer restriction of ADR 0075. Recommended answer: withdraw R34 as `not-copied` under product-parity/D46, as R31 was, and remove its parts from this ticket.
