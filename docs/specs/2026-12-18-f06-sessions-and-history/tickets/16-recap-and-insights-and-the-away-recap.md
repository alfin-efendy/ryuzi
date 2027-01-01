---
id: f06-sessions-and-history/16
type: story
title: "/recap and the away recap"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [sessions/recap]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: /recap and the away recap

## Outcome

`/recap` writes a one-line recap of the Session now. The shell writes a recap when the user returns after 5 or more minutes away, unless `awaySummaryEnabled` or `RYUZI_ENABLE_AWAY_SUMMARY` turns it off. A script gets the recap of a Session with `-p "/recap"`. Demo path: run `/recap` after two Turns and compare with the fixture.

## Why

Nothing records `/recap` or the away recap, and Ryuzi lists the command and does nothing on Enter. Spec: f06-sessions-and-history R30.

By ADR 0004 the reference's `CLAUDE_CODE_ENABLE_AWAY_SUMMARY` is `RYUZI_ENABLE_AWAY_SUMMARY`. A recording sets the reference's name and a Ryuzi test sets Ryuzi's.

Static reading of the reference, which the recordings confirm or correct:

- `/recap` forks the last Turn's context and adds one user message that asks for the recap (chunk-21f514sa.js offset 34387, chunk-wnr9wz0f.js offset 1665). The request runs one Turn with every tool denied. Its text is cut to 400 characters and is not written to the transcript. Its results are `Nothing to recap yet — send a message first.` when no Turn has run, `Recap cancelled.` after an abort and `Couldn't generate a recap. Run with --debug for details.` on a failure.
- `/recap` also runs in print mode (`supportsNonInteractive:!0` in chunk-nwkv1jsp.js). Ryuzi sends the text to the Provider there.
- The away recap's gate is: the variable falsy gives off, truthy gives on, print mode gives off, `awaySummaryEnabled` set to `false` gives off, otherwise on (chunk-wnr9wz0f.js offset 700). The shell writes it as a `system` record of subtype `away_summary` (the record's shape is f01's).
- The shell prepares the away recap 3 minutes after the Turn ended while the window has no focus, or after 0.8 of the prompt cache's lifetime when that is shorter, and shows it when the user returns after 5 minutes (chunk-7efwbsvy.js offset 2107644, `geo=180000`).
- The shell skips the away recap when fewer than 3 prompts were typed, when fewer than 2 prompts were typed since the last recap, when a draft is in the composer, when background work or a loop's wake-up is pending, when a recap is already being written, when the prompt cache's age is unknown or older than 0.9 of its lifetime, when the account is at or near a rate limit, when the last reply was billed to usage credits, and after three failures in one Turn (the same place). It adds ` (turn off recaps in /config)` to the first 3 recaps.
- The lifetime is the one the client chose for the last main request, and it is 5 minutes by default, also with caching turned off. So a Provider without a prompt cache counts as a lifetime of 5 minutes.
- The request's instruction asks for under 40 words in 1 or 2 plain sentences, no markdown, the overall goal and current task first and then the one next action. This is prose sent to the Provider: Ryuzi words it itself and compares the facts (ADR 0025, ADR 0079).

## Interfaces

Consumes (exists at this ticket's base):
- The command menu row for `/recap`, which does nothing on Enter (existing).
- The helper request path to the Active Model's Provider and its configured helper Model (existing, ADR 0007, ADR 0036) and the consent check before a request that carries history (existing, ADR 0075).
- The settings reader, which accepts `awaySummaryEnabled` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/recap` and the away recap are recorded as tests/fixtures/sessions/recap-120x40.json and tests/fixtures/sessions/away-recap-120x40.json. The cases are (a) `/recap` after two Turns, with no Turn, and with the mock's reply cut off; (b) the away recap after 3 prompts and an idle of at least 5 minutes with `ENABLE_PROMPT_CACHING_1H` set so that the cache is not stale, with the default settings, with `awaySummaryEnabled` set to `false`, with `CLAUDE_CODE_ENABLE_AWAY_SUMMARY` set to `1` and to `0`, with 2 prompts, with a draft in the composer, and a second time after one more prompt. Each case names the requests that the mock receives, when each is sent, the rows on screen and the files written. The print cases, recorded as tests/fixtures/sessions/recap-print.json, are `-p "/recap"` with `--resume` of a Session with two Turns, in a new Session, and with the mock's reply cut off, each in text, json and stream-json output, with stdout, stderr, the exit status, the requests and the journal. The conditions that the harness cannot reach (a rate limit near its end, usage credits) stay in the fixture as static reading. Verify: manual: the fixtures exist and `make docs-check` accepts them, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a Session with a Turn, when `/recap` runs, then the one helper request holds the Session's messages and one final user message that asks for a recap in under 40 words, no tool is run, the text shown is cut to 400 characters, and the Session's journal gains no record of the recap, as tests/fixtures/sessions/recap-120x40.json records. The request is compared by those facts and not by its words. The three result texts above appear in their cases. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given a shell Session with 3 prompts, when the user returns after 5 minutes, then the recap row, the `away_summary` record and the helper request equal tests/fixtures/sessions/away-recap-120x40.json for each setting of the recording, and no request is sent for the cases that the recording shows skipped. A recap is never requested before a prompt was submitted in this launch (ADR 0007), so a reopened Session left idle without a new prompt sends nothing. Verify: a test at the shell seam compares the fixture, with the clock under the test's control.
- [ ] AC4 Given each skip condition of the static reading that Ryuzi can know (the draft, pending background work or a loop's wake-up, a recap being written, the age of the cache, a rate limit that the Provider reported, three failures in one Turn), then no recap is requested. Given a Provider without a prompt cache, then the age counts against 5 minutes. Verify: a test at the shell seam per condition, with the clock under the test's control, counts the requests.
- [ ] AC5 Given `/recap` as the prompt of a print run, then stdout, stderr, the exit status, the records and the one helper request equal tests/fixtures/sessions/recap-print.json in each output format, and the text `/recap` itself reaches no Provider. No away recap is ever written in print mode. Once f01-cli-and-print/28 is done, the command stands in its table as one that runs. Verify: a test at the executable seam compares the fixture and reads the mock's log.
- [ ] AC6 The ledger row of R30 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. Print mode at AS1: argv and pipes in, stdout, stderr and the exit status out.

## Scope

Owns: sessions/recap.
Touches shared: the helper request path (F05) and how print mode dispatches a built-in command (f01-cli-and-print/28).
Out of scope: `/insights` (22), the keys that drive the pickers and selectors (F02), the records on stdout (F01), the remote recap (R33, deferred) and the other rows of this family.

## Open questions

None.
