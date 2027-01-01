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

`--tools` sets which built-in tools a Session offers, and the calls of one reply run at the same time where the tool is read-only for that input, up to `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY`. Demo path: start a print run with `--tools` and a reply with several read-only calls and compare the offer and the order of the results with the recordings.

## Why

Ryuzi does not accept `--tools`, and nothing records which calls run together or the concurrency variable. Spec: f08-actions-and-tools R23, R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `--tools` and the concurrency of one reply's calls with `CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY` are recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--tools` with a list, with an empty value and with an unknown name, then the offered tools, stderr and the exit status equal the recordings. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given a reply of several calls, when the tools are read-only for their inputs, then they run together up to the variable, and calls that are not read-only run alone, as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger rows of R23, R24 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: tools/tool-set.
Touches shared: the root option parser (one option).
Out of scope: `--allowedTools` and `--disallowedTools` (F09).

## Open questions

None.
