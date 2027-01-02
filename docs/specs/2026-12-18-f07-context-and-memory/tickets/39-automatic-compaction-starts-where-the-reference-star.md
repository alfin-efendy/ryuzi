---
id: f07-context-and-memory/39
type: story
title: "Automatic compaction starts where the reference starts it"
status: ready-for-agent
blocked_by: []
covers: [R37]
areas: [compaction/threshold]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: Automatic compaction starts where the reference starts it

## Outcome

A conversation compacts itself at the same number of tokens as the reference's, before its next request no longer fits. Demo path: set `autoCompactWindow` to 200000, let the mock Provider report 190000 input tokens and see the summary request before the next prompt's.

## Why

Two measured differences stand in the ledger row of R37, and tickets 33, 34 and 36 each leave them out. Spec: [f07-context-and-memory R37](../spec.md#requirements).

- With `autoCompactWindow` at 200000 the reference compacts once a reply reports 190000 input tokens, where Ryuzi waits for 200000 (`AutoCompact::past` in `crates/ryuzi-engine/src/application/chat.rs` takes a chosen window as the threshold). Ryuzi's request can then be refused as too long before it compacts.
- After two rounds of reads in one Turn, the reference's request after the summary names the earlier round's file in a reminder without its contents, and the shell draws `⎿  Referenced file notes1.txt` under the reads (cases `after-second-round` and `screen-two-rounds-*`; 2.1.337 drew `⎿  Read notes1.txt (1 line)`). Ryuzi's request carries none and draws no such row.

The recording confirms the threshold: the window, less 20,000 tokens for the Model's output, less 13,000 tokens, for a chosen window and for the Model's own (167,000 for a window of 200,000, and 967,000 for 1,000,000). The percentage variable takes its percent of the window less 20,000 and can only lower the threshold. The count is the input, cache and output tokens of the last reply plus an estimate of what follows it. Without a chosen window, sonnet 4.5 (also `[1m]`), opus 4.5 and haiku 4.5 do not compact by themselves, while sonnet 4.6, opus 4.6 and the 5.5 Models do (cases `no-window-*`). Ryuzi does not copy this exception ([ADR 0114](../../../adr/0114-compact-early-for-every-model-whose-window-is-known.md)).

2.1.353 changed the estimate for what the Provider has not counted yet: with telemetry off automatic compaction "no longer starts too late with code or non-English text, and Claude reads messages sent during it right after". Ryuzi takes four bytes for a token (`context_size` in `crates/ryuzi-engine/src/application/chat.rs`), which is too few tokens for both kinds of text. After a count of 100,000 at a window of 200,000 the reference compacts for a pending prompt of 236,592 characters of English, 116,546 of program code or 73,859 of Japanese (cases `pending-*`).

## Interfaces

Consumes (exists at this ticket's base):
- The automatic window, the percentage and the enabled state, and the summary request before a prompt and between rounds (existing).
- The attachment of a finished Read after a compaction, `compaction_restores_a_finished_read_as_an_attachment_before_the_next_prompt` (existing).
Produces (exact, because 34 builds on it):
- `the compaction threshold in tokens that the engine reports for the running Model and its settings`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/context/auto-compact-threshold-print.json holds the thresholds on both sides, which Models compact without a chosen window, the sizes of three kinds of pending prompt, the requests after a compaction of two rounds, a message typed during the summary and the screen rows, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs its cases, then it compacts at the recorded counts and not below them. The cases that ADR 0114 names are the exception: there Ryuzi compacts at the window less 33,000 tokens, as for the other Models. Verify: a test at the executable seam compares each case.
- [ ] AC3 Given two rounds of reads before the compaction, then the next request names the files of the recording in its place and form (a path without contents), and the shell draws the rows of the `screen-two-rounds-*` cases. Verify: a test at the executable seam compares the request, and the test of `tests/fixtures/context/auto-compact-screen-120x40.json` takes the row of the case with two rounds from the new fixture.
- [ ] AC4 Given a pending prompt of each of the three kinds of text, then Ryuzi compacts no later than the recording does, and for English prose not before 80% of the recorded size. Verify: a test at the executable seam with the recorded sizes.
- [ ] AC5 Given a message that is typed while the automatic summary runs, then the first request after the summary carries it, in the recorded place: after the pending prompt, or beside the tool result between rounds (cases `typed-during-summary-*`). Verify: a test at the shell seam with a held summary compares the request.
- [ ] AC6 Given automatic compaction turned off, or a Model whose window nobody reports, then no summary is requested at any count, as today. Verify: the `auto_compact_print_*` tests stay green.
- [ ] AC7 The ledger row of R37 cites the new fixture and tests and loses both differences and the estimate from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Edge cases to pin

- A history of one exchange, with one round of a tool, is not compacted at any count: the compaction fails with `too_few_groups` and the request is sent (case `single-round-too-few-groups`).
- A 4.5 Model compacts at the threshold with and without a chosen window (cases `window-200000-*` and ADR 0114).
- A message typed during the summary shows as queued with `Queued · ctrl+x ctrl+s to send now` (cases `typed-during-summary-*`).
- The reference takes a window of 1,000,000 for a Model name that it does not know (case `no-window-mock-local-model`). AC6 is about a window that nobody reports to Ryuzi.

## Test seam

AS1 of the root spec against the loopback Provider, whose scripted replies report the `usage`. The row of AC3 is read at AS2, 120x40.

## Scope

Owns: compaction/threshold.
Touches shared: the engine's context reading (34 shows it) and the history after a summary.
Out of scope: the warning row (34), the message for a request that no longer fits (33), the screen after a compaction (36, done) and `/autocompact` (25).

## Hints (may be stale)

The comment in `AutoCompact::past` says that the automatic window reserves the Model's output within a measured scale of 400,000 tokens. On 2.1.358 opus 5.5 without a chosen window compacts at 967,000, not within 400,000 (case `own-window-opus55`), so that scale no longer guards the threshold. ADR 0055 uses the 400,000 only as the scale of `/context`.

## Open questions

None.
