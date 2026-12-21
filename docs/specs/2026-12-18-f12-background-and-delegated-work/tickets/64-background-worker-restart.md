---
id: f12-background-and-delegated-work/64
type: story
title: "Restart a crashed background worker from its journal"
status: ready-for-agent
blocked_by: [63]
covers: [R40]
areas: [background-worker-restart]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 64: Restart a crashed background worker from its journal

## Outcome

Demo path: Terminate a test worker twice and watch its replacements reopen the same conversation.

## Why

An unexpected exit must preserve the job without duplicating a Turn. Spec: f12-background-and-delegated-work R40.

## Interfaces

Consumes (exists at this ticket's base):
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
- `A record in the profile per background Session` (from 16)
- Session journal reopen (existing).
Produces (exact, because later tickets and the ledger build on it):
- `the service restarts a crashed worker under the same Session id`

## Acceptance criteria

- [ ] AC1 After a completed Turn terminate only the recorded Ryuzi worker. Retain the job without a live pid, then restart around ten seconds later with a new pid and start time, the same id and no request. Verify: AS4 against `agents-list-piped.json` expected.exitedOnItsOwn and expected.afterRestart. Compare event order and the recorded timing window with scheduling tolerance.
- [ ] AC2 Repeat the two exits of `worker-second-crash-piped.json` run 3. Preserve the single Turn and re-register the worker each time. An intentional shutdown must cancel a pending restart. Verify: AS4 compare expected.agentsJson, expected.files and expected.providerRequests. Check for no replacement through another restart interval on shutdown.
- [ ] AC3 Add crash proof to R40. Keep gaps for unbuilt service paths. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Reuse the imported evidence. No harness launch needs an outside kill.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-worker-restart.
Touches shared: worker supervision.
Out of scope: manual respawn and logs.

## Open questions

None.
