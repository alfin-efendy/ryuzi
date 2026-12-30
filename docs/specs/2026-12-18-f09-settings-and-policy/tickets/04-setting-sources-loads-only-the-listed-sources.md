---
id: f09-settings-and-policy/04
type: story
title: "--setting-sources loads only the listed sources"
status: ready-for-agent
blocked_by: [03]
covers: [R6]
areas: [settings/source-filter]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: --setting-sources loads only the listed sources

## Outcome

`--setting-sources` loads only the listed user, project and local sources, never filters `--settings`, and refuses an unknown source with exit 1 and no request. Demo path: run `ryuzi -p --setting-sources user` in a workspace whose project file sets `model`, and compare the Model sent with the recording.

## Why

Ryuzi shows `--setting-sources` in help only and refuses it as an unsupported invocation. `tests/fixtures/settings/setting-sources-print.json` records the print cases and is compared by no test. Spec: f09-settings-and-policy R6.

## Interfaces

Consumes (exists at this ticket's base):
- The `--settings` source: a settings source ranked after the local file and before managed settings, loaded from the file or the inline JSON that `--settings` names, in print mode and in the shell (from 03).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the cases that `setting-sources-print.json` marks as not measured, through the stock harness (print mode and a terminal, against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home): an empty `--setting-sources` value, a name given twice, a name in another letter case, and the shell started with `--setting-sources user`. Each run records stdout, stderr, the exit status, the number of requests and the model of the request. Verify: manual: the fixtures exist in `tests/fixtures/settings/`, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given user, project and local files that set `claude-sonnet-4-6`, `claude-opus-4-6` and `claude-haiku-4-5`, when `ryuzi -p "Reply with one line."` runs in an untrusted workspace with `--setting-sources user`, `--setting-sources project` and `--setting-sources project,local`, then the request's model is `claude-sonnet-4-6`, `claude-opus-4-6` and `claude-haiku-4-5`. Verify: a test at the print seam compares the cases of `tests/fixtures/settings/setting-sources-print.json`.
- [ ] AC3 Given `--setting-sources user --settings '{"model":"claude-opus-4-8"}'`, then the request's model is `claude-opus-4-8`, so the filter does not apply to `--settings`. Verify: a test at the print seam compares the last case of the same fixture.
- [ ] AC4 Given `--setting-sources nope`, when a print run starts, then stdout is empty, stderr is exactly `Error processing --setting-sources: Invalid setting source: nope. Valid options are: user, project, local` followed by a line feed, the exit status is 1, no request is sent, and nothing is written to the profile, the temporary folder or the workspace (ADR 0045). Verify: a test at the print seam compares the `negativePaths` entry of the same fixture.
- [ ] AC5 Given the cases of AC1, then Ryuzi ends as the recordings say, in print mode and in the shell. Verify: a test at the print seam and a test at the shell seam compare the fixtures of AC1.
- [ ] AC6 The ledger row of R6 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk. AS2 for the shell: a pseudo-console at 120x40 on conhost, observed through the request the mock Provider receives.

## Scope

Owns: settings/source-filter.
Touches shared: none.
Out of scope: Safe mode (05) and restricted mode (06).

## Open questions

None.
