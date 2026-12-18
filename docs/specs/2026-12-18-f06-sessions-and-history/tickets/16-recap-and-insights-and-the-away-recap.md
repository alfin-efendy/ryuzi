---
id: f06-sessions-and-history/16
type: story
title: "/recap and /insights, and the away recap"
status: draft
blocked_by: []
covers: [R30, R38]
areas: [sessions/recap-insights]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: /recap and /insights, and the away recap

## Outcome

`/recap` writes a one-line recap of the Session now. The shell writes a recap when the user returns after 5 or more minutes away, unless `awaySummaryEnabled` or `RYUZI_ENABLE_AWAY_SUMMARY` turns it off. `/insights` generates its report. Demo path: run each and compare with the fixtures.

## Why

Nothing records `/recap`, the away recap or `/insights`, and Ryuzi lists both commands and does nothing on Enter. Spec: f06-sessions-and-history R30, R38.

By ADR 0004 the reference's `CLAUDE_CODE_ENABLE_AWAY_SUMMARY` is `RYUZI_ENABLE_AWAY_SUMMARY`. A recording sets the reference's name and a Ryuzi test sets Ryuzi's.

Static reading of the reference, which the recordings confirm or correct:

- `/recap` forks the last Turn's context and adds one user message that asks for the recap (chunk-21f514sa.js offset 34387, chunk-wnr9wz0f.js offset 1665). The request runs one Turn with every tool denied. Its text is cut to 400 characters and is not written to the transcript. Its results are `Nothing to recap yet — send a message first.` when no Turn has run, `Recap cancelled.` after an abort and `Couldn't generate a recap. Run with --debug for details.` on a failure.
- The away recap's gate is: the variable falsy gives off, truthy gives on, print mode gives off, `awaySummaryEnabled` set to `false` gives off, otherwise on (chunk-wnr9wz0f.js offset 700). The shell writes it as a `system` record of subtype `away_summary` (the record's shape is f01's).
- The shell skips the away recap when fewer than 3 prompts were typed, when a draft is in the composer, when background work is pending, when a recap is already being written, and when the prompt cache is older than 0.9 of its time to live (chunk-7efwbsvy.js offset 2107644). It adds ` (turn off recaps in /config)` to the first 3 recaps.
- The request's instruction asks for under 40 words in 1 or 2 plain sentences, no markdown, the overall goal and current task first and then the one next action. This is prose sent to the Provider: Ryuzi words it itself and compares the facts (ADR 0025, ADR 0079).
- `/insights` is a command that expands to a prompt. Before it does, it analyses every qualifying Session of the project with helper requests, writes an HTML report file, and builds the text the Model must repeat (chunk-dndtmzbf.js offset 116856). With no qualifying Session the text is `There's nothing to report yet (<n> session(s) found).` and `/insights needs a session with at least two of your messages, lasting about a minute or more.`

## Interfaces

Consumes (exists at this ticket's base):
- The command menu rows for `/recap` and `/insights`, which do nothing on Enter (existing).
- The helper request path to the Active Model's Provider and its configured helper Model (existing, ADR 0007, ADR 0036) and the consent check before a request that carries history (existing, ADR 0075).
- The settings reader, which accepts `awaySummaryEnabled` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/recap`, the away recap and `/insights` are recorded as tests/fixtures/sessions/recap-120x40.json, tests/fixtures/sessions/away-recap-120x40.json and tests/fixtures/sessions/insights-120x40.json. The cases are (a) `/recap` after two Turns, with no Turn, and with the mock's reply cut off; (b) the away recap after 3 prompts and an idle of at least 5 minutes with `ENABLE_PROMPT_CACHING_1H` set so that the cache is not stale, with the default settings, with `awaySummaryEnabled` set to `false`, with `CLAUDE_CODE_ENABLE_AWAY_SUMMARY` set to `1` and to `0`, and with 2 prompts; (c) `/insights` with no qualifying Session and with two seeded Sessions. Each case names the requests that the mock receives, the rows on screen and the files written. Verify: manual: the fixtures exist and `make docs-check` accepts them, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a Session with a Turn, when `/recap` runs, then the one helper request holds the Session's messages and one final user message that asks for a recap in under 40 words, no tool is run, the text shown is cut to 400 characters, and the Session's journal gains no record of the recap, as tests/fixtures/sessions/recap-120x40.json records. The request is compared by those facts and not by its words. The three result texts above appear in their cases. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given a shell Session with 3 prompts, when the user returns after 5 minutes, then the recap row, the `away_summary` record and the helper request equal tests/fixtures/sessions/away-recap-120x40.json for each setting of the recording, and no request is sent for the cases that the recording shows skipped. A recap is never requested before a prompt was submitted in this launch (ADR 0007), so a reopened Session left idle without a new prompt sends nothing. Verify: a test at the shell seam compares the fixture, with the clock under the test's control. It waits for the answer to Open question 3.
- [ ] AC4 Given Sessions in the project, when `/insights` runs, then the requests that the mock receives, as their count and the facts each carries, the file written and the text that the command expands to equal tests/fixtures/sessions/insights-120x40.json, and the Model's reply is shown as a Turn. With no qualifying Session the command expands to the two sentences above. Verify: a test at the shell seam compares the fixture. It waits for the answers to Open questions 1 and 2.
- [ ] AC5 The ledger rows of R30 and R38 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/recap-insights.
Touches shared: the helper request path (F05).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01), the remote recap (R33, deferred) and the other rows of this family.

## Open questions

- 1. What may `/insights` send, and may it leave out the parts that need a hosted service or auto mode? The reference sends the content of every qualifying Session of the project to the model, adds a recommendation about auto mode, which Ryuzi does not offer (ADR 0025), and can add statistics of remote Sessions (hosted, ADR 0076). Under ADR 0075 a Session made with another Provider's Models may not go to the Active Model's Provider without consent. Recommended answer: send only Sessions whose history may go to the Active Model's Provider, count the others as left out as the reference counts the Sessions it cannot confirm, leave out the auto mode recommendation and the remote statistics, and record them as deliberate differences.
- 2. Is `/insights` split into its own ticket? It needs helper requests per Session, a report file and a command expansion, which is more than one `M` ticket with `/recap`. Recommended answer: yes.
- 3. How does the away recap's condition on the prompt cache's age apply to a Provider that has no prompt cache? The reference skips the recap when the cache is stale. Recommended answer: for such a Provider the condition does not apply, and the other conditions decide.
