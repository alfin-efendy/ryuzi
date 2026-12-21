---
id: f12-background-and-delegated-work/19
type: story
title: "Restart selected background Sessions with respawn"
status: ready-for-agent
blocked_by: [17]
covers: [R48]
areas: [background-respawn]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: Restart selected background Sessions with respawn

## Outcome

Demo path: Restart one of two jobs, then restart all and compare registrations.

## Why

A user can switch workers to the current version without another Turn. Spec: f12-background-and-delegated-work R48.

## Interfaces

Consumes (exists at this ticket's base):
- `a Client can list the service’s Sessions and stop one by short id` (from 17)
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
Produces (exact, because later tickets and the ledger build on it):
- `respawn` for one id or `--all`

## Acceptance criteria

- [ ] AC1 For one running job reproduce the success bytes and exit status of `worker-second-crash-piped.json` expected.respawn. Compare new pid, identity, history, sibling and request count in a two-job run. Verify: AS4 against expected.agentsJson, expected.files and a new `respawn-piped.json`. Use a normal active job for the new case.
- [ ] AC2 Record --all with two jobs and with no jobs, omitted argument, stopped id and unknown id. Compare stdout, stderr, status, affected jobs and journal effects including failure. Verify: AS4 compare each case with the same print fixture and `chunk-06334fgv.js` lRc.
- [ ] AC3 Hold a prompt reply through respawn. Match the recorded wait, interruption or refusal and check every journal line is complete. Verify: AS4 compare the held case timestamps, registration and final history. If the command arrives outside the Turn, label it inconclusive and keep that gap.
- [ ] AC4 Update R48 with 19 and all recorded and outstanding cases. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Seed a completed print conversation with -p --session-id <known UUID>. Use --bg --resume with that full id, then stop by its first eight characters (bg-resume.json expected.idle). Never use --bg --session-id to choose a short id (bg-launch-piped.json negativePaths[3]). Finish each case with stop for each surviving Session and check service exit. Never interpolate a random short id or mix terminal and print launches. Seed both conversations before starting either worker. Use distinct prefixes and b2.held for the mid-Turn case. Capture registrations before and after via sequential agents --json launches. Use the known id only for the original job and compare any replacement id with `chunk-06334fgv.js` lRc.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-respawn.
Touches shared: command parser and service worker replacement.
Out of scope: automatic crash recovery (64).

## Open questions

None.
