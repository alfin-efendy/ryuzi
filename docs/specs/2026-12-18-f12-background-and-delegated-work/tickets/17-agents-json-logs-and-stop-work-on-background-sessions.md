---
id: f12-background-and-delegated-work/17
type: story
title: "List and stop background Sessions on a pipe"
status: ready-for-agent
blocked_by: [63]
covers: [R40, R41, R45]
areas: [background-commands]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: List and stop background Sessions on a pipe

## Outcome

Demo path: Run agents --json, stop the listed job and find it again with --all.

## Why

Clients need job state after a worker or the whole service exits. Spec: f12-background-and-delegated-work R40, R41, R45.

## Interfaces

Consumes (exists at this ticket's base):
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
- `A record in the profile per background Session` (from 16)
Produces (exact, because later tickets and the ledger build on it):
- `live Session registration in the profile with pid, identity, cwd and status`
- `a Client can list the service’s Sessions and stop one by short id`
- `agents --json` with optional `--all` and `--cwd`

## Acceptance criteria

- [ ] AC1 Compare piped agents, an empty list, --all and an unknown option. Preserve formatting and ordering. Verify: AS4 byte and status tests against `agents-list-piped.json` expected.agentsPiped, noSession, format, order and negativePaths[1].
- [ ] AC2 Hold then release a Turn. Compare all fields during and after it, at idle without a prompt and after stop including service exit. Omit only the generated label until 21. Exercise stale and restarted entries using the recorded registrations without depending on 64. Verify: AS4 compare expected.running.duringTurn, expected.running.afterTurn, expected.idleWithoutPrompt, expected.stopped, expected.exitedOnItsOwn and expected.afterRestart.
- [ ] AC3 Filter equal, nested and unrelated directories with --json --cwd and --all. Keep equal and descendant paths, excluding absolute relatives and a first component of two dots. Verify: AS4 against `chunk-2jcy6e18.js` (u and cwd) and `agents-filters-120x40.json` expected.agentsJsonAll. Add `agents-cwd-piped.json` using the Workspace, its parent and a sibling as filter arguments for the same known Session.
- [ ] AC4 Register an interactive Session. Include pid, cwd, kind interactive and startedAt plus sessionId, name, status and waitingFor when present and applicable. Exclude parked jobs and duplicate pids. Verify: AS4 with a second Ryuzi Client against `chunk-2jcy6e18.js` (kind, parkedJobId and waitingFor). Mark this concurrent case read from source and not measured.
- [ ] AC5 Stop a running job by id and repeat with kill. Compare output and exit, keep the job and journal and observe the worker tree exit within a one-second test bound. Repeat stop without starting a process. Verify: AS4 process handles and `stop-and-kill.json` expected.stop, expected.kill and expected.stopAgain.
- [ ] AC6 Compare both commands for an unknown id and a missing argument. Inject an unconfirmed stop and require failure without success output. Verify: AS4 compare negativePaths of `stop-and-kill.json`. Check the injected fault locally under the family error rule and mark it unmeasured.
- [ ] AC7 After the last stop, wait through the real five-second idle interval. Listing jobs must not defer exit. Check lock and status cleanup and a new cold launch. Verify: AS4 against `stop-and-kill.json` expected.stop.service with a monotonic clock. Stop a worker awaiting permission and assert no pending Action runs.
- [ ] AC8 Record 17 for R41 and R45, noting the source case. Add idle exit proof to R40 and preserve open gaps. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Seed a completed print conversation with -p --session-id <known UUID>. Use --bg --resume with that full id, then stop by its first eight characters (bg-resume.json expected.idle). Never use --bg --session-id to choose a short id (bg-launch-piped.json negativePaths[3]). Finish each case with stop for each surviving Session and check service exit. Never interpolate a random short id or mix terminal and print launches.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-commands.
Touches shared: Session registration and service requests.
Out of scope: logs (65), terminal list (67), automatic restart (64) and labels (21).

## Open questions

None.
