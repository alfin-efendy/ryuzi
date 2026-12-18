---
id: f06-sessions-and-history/15
type: story
title: "Prompt history and the child Session marker"
status: ready-for-agent
blocked_by: []
covers: [R28, R29]
areas: [sessions/history-and-child]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Prompt history and the child Session marker

## Outcome

The shell recalls the prompts of earlier launches from `history.jsonl`. With `RYUZI_SKIP_PROMPT_HISTORY` set it writes no prompt history and keeps no transcript, and says so. A Session that inherits `RYUZI_CHILD_SESSION` keeps no transcript and says so, unless `RYUZI_FORCE_SESSION_PERSISTENCE` is set. Demo path: launch twice and press Up; launch with each variable and look at the notice and the project folder.

## Why

The recall of earlier launches' prompts from `history.jsonl` is not proven. Ryuzi reads none of the three variables. Spec: f06-sessions-and-history R28, R29.

By ADR 0004 the reference's `CLAUDE_CODE_SKIP_PROMPT_HISTORY`, `CLAUDE_CODE_CHILD_SESSION` and `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE` are `RYUZI_SKIP_PROMPT_HISTORY`, `RYUZI_CHILD_SESSION` and `RYUZI_FORCE_SESSION_PERSISTENCE` in Ryuzi. A recording sets the reference's names and a Ryuzi test sets Ryuzi's.

Static reading of the reference, which the recordings confirm or correct:

- The skip variable turns off more than the prompt history. It also keeps the shell from saving a transcript (chunk-apeq4vjx.js offset 547396, cause `skip_prompt_history`). The shell shows a high-priority notice, once per Session: `Transcript saving is off — CLAUDE_CODE_SKIP_PROMPT_HISTORY is set`, then dim ` · --resume will not find this session; if unintended, unset it and restart` (chunk-7efwbsvy.js offset 814119). Under ADR 0003 and ADR 0004 the variable in the text is `RYUZI_SKIP_PROMPT_HISTORY`.
- The child marker alone is not enough. The cause `nested_marker` needs the marker, an interactive session, no force variable, and one more condition: the skip variable, `CLAUDE_CODE_STARTER_SAVES_NOTHING` (a switch of R42, which is withdrawn) or a vendor flag pinned off (chunk-5vzx66w2.js offset 2148). Its notice is `Transcript saving is off — inherited CLAUDE_CODE_CHILD_SESSION marker`, then dim ` · restart with CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 to keep future transcripts`. With Ryuzi's names the text names `RYUZI_CHILD_SESSION` and `RYUZI_FORCE_SESSION_PERSISTENCE`.
- If the recording shows that the marker alone keeps the transcript, Ryuzi follows the recording, and the gap or proof text of R29's ledger row names the extra condition.

## Interfaces

Consumes (exists at this ticket's base):
- The prompt history that Ryuzi appends to `history.jsonl` with the project and the Session (existing).
- The composer's history recall by the Up key (F02's `history:*` actions, existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's recall across launches, the skip variable, the child marker and the force variable are recorded as tests/fixtures/sessions/history-recall-120x40.json and tests/fixtures/sessions/child-session-marker-120x40.json. The cases are (a) two prompts in one launch, then Up in the next launch; (b) the same with the skip variable set in the first launch, and in the second; (c) the marker alone; (d) the marker with the skip variable; (e) the marker with the force variable; (f) the skip variable with the force variable. Each case names the rows of the notice, the project folder's files, `history.jsonl`, and the record of the Session in `.claude.json` if it changed. Case (c) to (f) also run in print mode with `-p`. The `STARTER_SAVES_NOTHING` case is run once to reach the cause `nested_marker`, as a recording aid only. Verify: manual: the fixtures exist and `make docs-check` accepts them, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given two prompts submitted in an earlier launch, when the next launch presses Up, then the composer shows the recalled prompt as tests/fixtures/sessions/history-recall-120x40.json records, with the order, the project filter and the Session filter that it records. Given `RYUZI_SKIP_PROMPT_HISTORY` in the earlier launch, then nothing is written to `history.jsonl` and nothing is recalled. Given it in the next launch, then Up recalls nothing, as recorded. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given `RYUZI_SKIP_PROMPT_HISTORY` set, when the shell starts and a prompt is submitted, then the project folder holds no journal for that Session and the notice of the recording is shown once, with `RYUZI_SKIP_PROMPT_HISTORY` named in it. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given `RYUZI_CHILD_SESSION` as the cases of the recording set it, when a Session starts, then it keeps a transcript or keeps none and shows the notice as each case of tests/fixtures/sessions/child-session-marker-120x40.json records, and with `RYUZI_FORCE_SESSION_PERSISTENCE` it keeps a transcript. The print cases write no notice and keep or drop the transcript as recorded. Verify: a test at the shell seam and a test at the executable seam compare the fixtures.
- [ ] AC5 The ledger rows of R28 and R29 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider. The print cases run at AS1.

## Scope

Owns: sessions/history-and-child.
Touches shared: the composer history keys (F02), which this ticket only reads.
Out of scope: the keys that drive the pickers, the selector and the history search (F02), the records on stdout (F01), `RYUZI_CHILD_SESSION` as a variable that Ryuzi sets for its own child processes (F12), and the other rows of this family.

## Open questions

None.
