---
id: f02-terminal-interaction/74
type: story
title: "Clean invisible characters on Enter and hold prompts for review"
status: ready-for-agent
blocked_by: [43]
covers: [R78]
areas: [composer/prompt-cleaning]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 74: Clean invisible characters on Enter and hold prompts for review

## Outcome

Demo path: Submit text containing a bidi override. Read the removal notice, inspect the cleaned draft and press Enter again to send the reviewed text.

## Why

A marker on screen cannot prevent a hidden character from changing the submitted prompt. Spec: f02-terminal-interaction R78.

## Interfaces

Consumes (exists at this ticket's base):
- The three recorded display variants and deferred comparisons (from 43).
- Existing paste placeholders, draft cursor, submission handler and mock Provider.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `prompt-cleaning-120x40.json` through the stock harness. Capture before Enter, after Enter and after editing or confirming a held draft. Include one and multiple removals, a clean control, a draft emptied by cleaning, a bidi override (U+202E), a cleaned slash or ! prefix, and text inside a paste placeholder. Include the script cases in AC2. Verify: inspect draft, cursor, notice, transcript, paste text and mock request count and contents at each step.
- [ ] AC2 Match `chunk-sgwgm3b0.js` `ub` and `ef` for zero-width characters, bidi controls, tags, selectors and other removals. For U+200B test Latin text, Khmer, Thai, Lao and Myanmar, plus an ASCII digit on either side of a qualifying script and digits alone (`Ya`, `Vd`, `Ua`). Verify: compare AC1 and table-test retained and removed neighbours, including joiners and emoji, with counts by class.
- [ ] AC3 Apply `chunk-19h2agpx.js` `Xpt` and `Fc` on Enter to the draft and its referenced pasted text. Match the resulting placeholder, cleaned content, cursor and removal count. Verify: test a changed paste line count and compare AC1 with the final mock request. The pre-Enter draft retains the input after ordinary paste normalisation (`chunk-7efwbsvy.js` `NC`).
- [ ] AC4 After removal, follow `DFn` for non-prompt mode, empty text, bidi removal, leading `/` or `!` and the `hG` matches. Keep review cases editable without sending. Ordinary cleaned text proceeds on that Enter. Verify: compare the first and second submissions, including an edit before confirmation and no request for an empty result. Test the guard branches separately.
- [ ] AC5 Show `wYt`’s singular or plural notice for `cleaned`, `review` or `empty` as selected at `prompt-invisible-removed`. Verify: replay AC1 and restore the omitted notice, prompt echo and request comparisons from `hidden-characters-120x40.json` (43) for unset, 1 and 0. Preserve the no-break space and four spaces from the tab. No display marker enters the request.
- [ ] AC6 Name the comparisons and remaining gaps in R78. Update the exclusions in 43’s fixture coverage without changing its observations. Verify: regenerate the index and run `make docs-check`.

## Test seam

Compare AS2 rows with mock Provider requests and test the character rules at the draft boundary. Use compact input and output pairs for source-only cases.

Use the stock harness for AS2 on conhost at 120x40 (ADR 0001). Save build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. Build unreachable cases from source and name the reason and symbols in `coverage`. If the recording contradicts this ticket, follow it and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: composer/prompt-cleaning.
Touches shared: the submit handler, draft and the replay exclusions after 43.
Out of scope: display rules (R54), cleaning on paste, launch prompts, telemetry and rewriting Provider instructions.

## Open questions

None.
