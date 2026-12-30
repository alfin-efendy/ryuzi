---
id: f08-actions-and-tools/22
type: story
title: "SendUserMessage and SendUserFile deliver in brief mode"
status: draft
blocked_by: []
covers: [R52]
areas: [tools/send-user]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: SendUserMessage and SendUserFile deliver in brief mode

## Outcome

The SendUserMessage and SendUserFile tools send the user a message or files where `--brief`, `RYUZI_BRIEF`, `RYUZI_PEWTER_OWL_TOOL` and `RYUZI_ATTACHMENTS_BY_PATH` allow. In brief mode a Turn ends only after SendUserMessage delivered the reply, unless the switch for that check is set. Demo path: run a brief print run and compare the offer, the calls and the end of the Turn with the recordings.

In a recording the reference's variables are set under their own names (`CLAUDE_CODE_BRIEF`, `CLAUDE_CODE_PEWTER_OWL_TOOL`, `CLAUDE_CODE_ATTACHMENTS_BY_PATH`, `DISABLE_BRIEF_MODE_STOP_HOOK`). Ryuzi's tests set the Ryuzi names of the same switches (ADR 0004), and Ryuzi never reads a `CLAUDE_*` variable.

## Why

Nothing records either tool or their gates, and Ryuzi has neither. Spec: f08-actions-and-tools R52.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's SendUserMessage and SendUserFile, their gates, the brief mode stop check and its switch are recorded as fixtures, from the reference build 2.1.337, run only through the stock measuring harness (print mode on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The recording holds the tool list and the definitions of both tools for each of these cases: no switch, `--brief` alone, `CLAUDE_CODE_BRIEF` alone, both, `CLAUDE_CODE_PEWTER_OWL_TOOL` alone and `CLAUDE_CODE_ATTACHMENTS_BY_PATH` alone, and `CLAUDE_CODE_ATTACHMENTS_BY_PATH` with brief mode on. It holds the result of a call to each tool, with and without a file, the request that follows a Turn that ended without SendUserMessage, and the same run with the stop check switched off. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each case of AC1 (with the Ryuzi names of the variables), then SendUserMessage and SendUserFile are each offered or not as recorded, and `--brief` alone has the effect that the recording shows. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given SendUserMessage is offered, then its input schema is `message`, `attachments` and `status` when brief mode is on, and `message` alone when only the PEWTER_OWL_TOOL switch offers it, and SendUserFile's input schema has the recorded members (`files`, `caption`, `status`, `display`). Descriptions are Ryuzi's own wording and are not compared. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 Given brief mode, an offered SendUserMessage, and a final reply that did not go through SendUserMessage, then the Turn does not end and the request that follows holds one added user-role message that is not the user's prompt, at the recorded place. Given the Turn then ends the same way again, then no second message is added and the Turn ends. Given a SendUserMessage call in that Turn that failed or was refused, then the added message differs as recorded. Given the stop check is switched off, then the Turn ends at once. Verify: a test at the print seam compares the fixtures. The message's wording is Ryuzi's own (ADR 0025): the test compares its place, its role, how often it is added and that it names the tool `SendUserMessage`, not its text.
- [ ] AC5 Given a call of SendUserMessage with and without an attachment, then the result text is `Message delivered to user.` followed, where files were attached, by the count text that the recording shows, and given a call of SendUserFile with `RYUZI_ATTACHMENTS_BY_PATH` set, then its result and the files on disk equal the recordings (the files are left unchanged, and nothing is uploaded to a hosted service). Verify: a test at the print seam compares the fixtures and observes the files.
- [ ] AC6 The ledger row of R52 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Edge cases to pin

- A sub-agent's Turn gets no stop check. The reference skips the check when the Turn has an agent id, and no recording of it is asked for.
- A Turn whose tools do not include SendUserMessage gets no stop check.

## Scope

Owns: tools/send-user, including the reading of `--brief` and `RYUZI_BRIEF` into the brief-mode switch that the tool offer and the stop check read. If f02-terminal-interaction/25 has already added that reading, this ticket uses it.
Touches shared: none.
Out of scope: the `/brief` view and Ctrl+Shift+B (f02 R19), and the routes of SendUserFile's gate that need the Remote Control bridge or a remote environment (hosted, ADR 0076).

## Hints (may be stale)

In the reference, SendUserMessage is in `chunk-706v46py.js` (alias `Brief`, enabled when brief mode holds or the PEWTER_OWL_TOOL switch is set), SendUserFile in `chunk-epp9py4g.js` (enabled when brief mode is off and a bridge, a remote environment or the attachments-by-path variable is present), brief mode in `chunk-dtmdgz2w.js` and `chunk-8wnzpmd9.js` (`--brief` or `CLAUDE_CODE_BRIEF` sets the opt-in, which counts only when `CLAUDE_CODE_BRIEF` is set or a vendor flag is on), and the stop check in `chunk-7pst6nva.js`. The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The recording confirms or corrects these readings.

## Open questions

- What is Ryuzi's name for the switch `DISABLE_BRIEF_MODE_STOP_HOOK`? It has no `CLAUDE` prefix, so ADR 0004 does not map it and leaves it to the entry that first needs it. AC4 and AC1 wait for the answer.
