---
id: f12-background-and-delegated-work/63
type: story
title: "Host the background Session in a Windows pseudo-console"
status: ready-for-agent
blocked_by: [16]
covers: [R39, R40]
areas: [background-pty-host]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 63: Host the background Session in a Windows pseudo-console

## Outcome

Demo path: Launch a prompt, let its Client exit and inspect the worker at the next prompt.

## Why

Only tests currently host a pseudo-console. The service needs its own production adapter. Spec: f12-background-and-delegated-work R39, R40.

## Interfaces

Consumes (exists at this ticket's base):
- `A launch request from a client to the service` (from 16)
- `A record in the profile per background Session` (from 16)
- `The ADR of ticket 16, which names the service's lock, log, pipes and records` (from 16)
- The interactive shell and the engine Session (existing).
Produces (exact, because later tickets and the ledger build on it):
- `a live background Session with a worker id, terminal output, input, resize and shutdown`

## Acceptance criteria

- [ ] AC1 Replace the controlled worker with one headless pseudo-console and shell per accepted job. Start at 200 columns by 50 rows. Connect input, output, resize and termination to the service. Verify: AS4 two simultaneous jobs with different ids against `bg-launch-piped.json` expected.processes[1] and expected.profile. Resize one and check that only its output changes. Close all handles on startup failure.
- [ ] AC2 With a held mock, check Client exit before the first request, release the Turn and observe the same worker idle at an empty prompt with its journal. Launch without a prompt and observe no Turn. Verify: AS4 replay expected.streams, expected.launches, negativePaths[4] and `agents-list-piped.json` expected.running and expected.idleWithoutPrompt. Compare the main Turn only. Leave helper names and requests to 21.
- [ ] AC3 Given `--bg "<prompt>"` with no `--permission-mode`, and a Model reply that calls Bash with `mkdir marker`, then the Session runs in `default` mode: the call does not run, no `marker` folder appears, and the Session stays alive. Verify: an AS4 test with the mock Provider (ADR 0025: interactive mode starts in `default`; spec D6).
- [ ] AC4 Close R39 with 16 and 63 if fully proved. Add host proof to R40 and retain its other gaps. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Exercise worker shutdown through the service and release the supervisor by its recorded id until 17.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-pty-host.
Touches shared: launch acknowledgement and shell startup.
Out of scope: screen reconstruction (65), attachment (18) and restart (64).

## Open questions

None.
