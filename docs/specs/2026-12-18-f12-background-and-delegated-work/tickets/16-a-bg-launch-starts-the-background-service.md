---
id: f12-background-and-delegated-work/16
type: story
title: "Start a transient service and acknowledge a background launch"
status: ready-for-agent
blocked_by: []
covers: [R39, R40]
areas: [background-service]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: Start a transient service and acknowledge a background launch

## Outcome

Demo path: Run --bg twice in a trusted Workspace and inspect both acknowledgements and the single service lock.

## Why

A Client must know that ownership passed to the service before reporting success. Spec: f12-background-and-delegated-work R39, R40.

## Interfaces

Consumes (exists at this ticket's base):
- Root option parser, trust lookup and Session journals (existing).
Produces (exact, because later tickets and the ledger build on it):
- `A launch request from a client to the service`
- `A record in the profile per background Session`
- `The ADR of ticket 16, which names the service's lock, log, pipes and records`

## Acceptance criteria

- [ ] AC1 Write the service ADR. Specify one transient supervisor per profile, discovery by lock and live process identity, stale lock recovery, private control and worker pipes and the log and status locations. Name the Ryuzi executable roles and files. Define the launch request (Workspace, optional prompt, options), acknowledgement with Session id and short id, failure without transfer and a single journal writer. Define durable job state and per-process registration separately, including id, cwd, times, name, state and status. Assign terminal ownership to the worker, restart to 64 and idle exit to 17. Verify: review against `bg-launch-piped.json` expected.profile, expected.processes and expected.shortId, `chunk-he6aan4z.js` (pipe.key and O), `agents-list-piped.json` expected.afterRestart and `stop-and-kill.json` expected.stop.service. Run docs-check.
- [ ] AC2 Run both orderings of --bg with -p and an untrusted Workspace. Compare refusal bytes, status and lack of launch effects. Check that --session-id is ignored with a warning and a fresh id. Verify: AS4 against `bg-launch-piped.json` negativePaths[0], [2] and [3].
- [ ] AC3 Resolve RYUZI_DAEMON_COLD_START before daemonColdStart with transient as fallback. Race two cold Clients and reuse the winner on a warm launch. Keep the process alive beyond the Client. Verify: setting tests including ask precedence against `chunk-5kmbjrwz.js` Psi, then AS4 lock, log and process checks against expected.profile.afterClient and expected.processes[0].
- [ ] AC4 On acceptance persist one job, preserve quoted prompt text and paths with spaces and return the recorded hint block. Cover a missing prompt and a warm launch. Before acknowledgement there is no success output or Provider request. Verify: AS4 compare both expected.launches and negativePaths[4], using `chunk-06334fgv.js` padEnd(26) after identity substitution. Use a controlled worker for acceptance until 63 connects the shell.
- [ ] AC5 If start fails or no acknowledgement arrives, report the cause in Ryuzi’s words, return failure and keep ownership with the caller. Verify: AS4 inject a failed launch and a silent endpoint. Assert no backgrounded output or duplicate writer. These faults are unmeasured (root detached work rule).
- [ ] AC6 Keep R39 partial until 63 and R40 partial for 63, 64, 17, persistent installation via ask and untested platform paths. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Replay existing fixtures under tests/fixtures/background/. End the controlled worker and supervisor by recorded id until 17 provides stop.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-service.
Touches shared: root parser and profile startup.
Out of scope: the pseudo-console (63), installed services and helper requests (21).

## Open questions

None.
