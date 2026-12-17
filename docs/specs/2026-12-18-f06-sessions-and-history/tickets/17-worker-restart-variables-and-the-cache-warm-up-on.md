---
id: f06-sessions-and-history/17
type: story
title: "Worker restart variables and the cache warm-up on reopen"
status: ready-for-agent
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

A Session whose worker was restarted resumes its interrupted Turn as the resume variables direct, `--reply-on-resume` queries at once, and a reopen warms the Provider's cache unless `CLAUDE_CODE_RESUME_CACHE_WARM` is false. Demo path: reopen with each variable set and compare the requests.

## Why

Nothing records a worker restart or the cache warm-up request, Ryuzi reads none of the resume variables, sends no warm-up and only parses `--reply-on-resume`. F12's supervisor starts the restart. Spec: f06-sessions-and-history R32, R34.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's resume variables, `--reply-on-resume` and the warm-up request (default and false) are recorded as fixtures. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each resume variable, when a Session reopens, then the request sent equals the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given a reopen, when `CLAUDE_CODE_RESUME_CACHE_WARM` is unset and false, then the warm-up request is sent and not sent as recorded. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 The ledger rows of R32, R34 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider.

## Scope

Owns: sessions/reopen-restart.
Touches shared: the request builder (F05) and the supervisor of F12.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
