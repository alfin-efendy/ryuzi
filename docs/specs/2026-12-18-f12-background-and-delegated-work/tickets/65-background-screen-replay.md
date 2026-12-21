---
id: f12-background-and-delegated-work/65
type: story
title: "Replay a background screen with logs"
status: ready-for-agent
blocked_by: [17]
covers: [R43]
areas: [background-screen-replay]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 65: Replay a background screen with logs

## Outcome

Demo path: Read a Session by id and name and compare its latest screen before and after stop.

## Why

The replay reflects the terminal viewport even for a much longer journal. Spec: f12-background-and-delegated-work R43.

## Interfaces

Consumes (exists at this ticket's base):
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
- `a Client can list the service’s Sessions and stop one by short id` (from 17)
Produces (exact, because later tickets and the ledger build on it):
- `logs replays the current worker screen or reports why it cannot`

## Acceptance criteria

- [ ] AC1 Maintain the worker screen across VT updates and resize. Compare the replay at startup, during the Turn and after it, including truecolor under NO_COLOR. Verify: AS4 render the bytes and compare cells to `logs-piped.json` expected.startWindow, duringTurn and afterTurn. Use the Ryuzi banner and default mode under ADR 0025.
- [ ] AC2 Feed the 900 numbered rows of `logs-retention-piped.json`. The held screen has no markers. The final viewport contains 42 consecutive markers and the end marker. Keep the full journal. Verify: AS4 against expected.logs including afterTurn.distinctMarkerRows and expected.files.
- [ ] AC3 Resolve id, prefix, name, two words and a word only found in the prompt. Compare stdout, stderr and exit codes including missing arguments. Verify: AS4 seed the recorded name until 21 and replay `logs-piped.json` expected.byPrefix, byName, twoWords, wordOfThePrompt and negativePaths.
- [ ] AC4 Compare failures after worker death, stop, service exit and removal. Verify: AS4 against expected.afterSessionProcessDied, afterStop and afterRm, using a missing job for the last case until 23. Check idle exit still occurs per `stop-and-kill.json` expected.stop.service.
- [ ] AC5 Keep R43 partial until 23 exercises real removal. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-screen-replay.
Touches shared: worker output and service screen request.
Out of scope: implementing rm or label generation.

## Open questions

None.
