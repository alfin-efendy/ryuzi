---
id: f08-actions-and-tools/10
type: story
title: "--tools sets the tool set and read-only calls run together"
status: ready-for-agent
blocked_by: []
covers: [R23, R24]
areas: [tools/tool-set]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: --tools sets the tool set and read-only calls run together

## Outcome

`--tools` sets which built-in tools a Session offers, takes `default` and the exclusion `!Bash`, and warns about an entry it cannot use. The calls of one reply run at the same time where the tool is read-only for that input, up to `RYUZI_MAX_TOOL_USE_CONCURRENCY`. Demo path: start a print run with `--tools` and a reply with several read-only calls and compare the offer and the order of the results with the recordings.

## Why

Ryuzi does not accept `--tools`, and nothing records which calls run together or the concurrency variable. Spec: f08-actions-and-tools R23, R24.

Static reading of 2.1.337, which the recording confirms or corrects:

- The value is a list of tool names, `default` for the default set, or an empty text for none (`chunk-ht86dyvc.js`). An entry that starts with `!`, also written `! Bash`, withholds a tool, a tool server's tool of that exact name too (`chunk-p9y6rpay.js`, `chunk-cw4tx8gp.js`).
- Five warnings say that an entry matches no built-in tool, names a rule and not a tool, was read as another entry, or has no tool name after `!`. On the screen the text is `matches no tool · check for typos`.
- At most 10 calls run together, whatever higher number the variable holds (`chunk-mhg2fd7f.js`).

What later versions changed or mended:

- 2.1.348: `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY` did not limit how many of a reply's tool calls ran at once. Ryuzi takes the mended behaviour.
- 2.1.353: with `--tools ""` the Model made up tool calls and results. It is now told that it has no tools.
- 2.1.353: calls that the Model put after a short `sleep`, or after a browser's wait, ran before the wait ended. They now wait for it.

The variable becomes `RYUZI_MAX_TOOL_USE_CONCURRENCY` ([ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md)).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. For `--tools`: a list, `default`, `default` with an exclusion, `!Bash`, `! Bash`, `!mcp__<server>__<tool>`, an unknown name, `Bash(ls)`, `!` alone and an empty text, in print mode and in the shell, each with the tools of the request, its system text about tools, stderr and the exit status. For one reply's calls: twelve reads, reads around a write, two writes, and a read after `sleep 2`, with the variable unset and at 1, 3 and 20, each with the times at which the calls start. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each form of `--tools`, then the offered tools, the warnings on stderr or on the screen and the exit status equal the recordings. Verify: a test at the executable seam and one at the shell seam compare the fixtures.
- [ ] AC3 Given `--tools ""`, then the request offers no tool, and the Model is told so, in Ryuzi's own words (ADR 0025). Verify: a test at the print seam reads the request.
- [ ] AC4 Given a reply of several calls, when the tools are read-only for their inputs, then they run together up to the variable and never more than 10 at a time, and calls that are not read-only run alone, as recorded. Given `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY` alone, then nothing changes. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 Given a call after a short `sleep` in the same reply, then it starts after the `sleep` has ended. Verify: a test at the print seam reads the order of the effects.
- [ ] AC6 The ledger rows of R23, R24 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/tool-set.
Touches shared: the root option parser (one option).
Out of scope: `--allowedTools` and `--disallowedTools` (F09).

## Open questions

None.
