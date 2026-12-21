---
id: f12-background-and-delegated-work/20
type: story
title: "/background, /stop and /daemon in the shell"
status: ready-for-agent
blocked_by: [40, 66]
covers: [R49, R50, R51]
areas: [background-slash]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: /background, /stop and /daemon in the shell

## Outcome

R49, R50 and R51 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: in the interactive shell, run `/background` after one Turn, and see the terminal freed and the Session listed by `agents --json`. Attach to it, run `/stop`, and see it stopped with its transcript kept. Run `/daemon` and read the service's state.

## Why

The open work of R49, R50 and R51. Spec: f12-background-and-delegated-work R49, R50, R51. Ryuzi lists the names of the three commands today and runs none. None has a recording yet: the first work of this ticket is to record the reference.

In every message below the reference's `claude` is Ryuzi's `ryuzi` (ADR 0003).

## Interfaces

Consumes (exists at this ticket's base):
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
- `--bg --resume <session-id> [prompt]` (from 66)
- `A launch request from a client to the service` (from 16)
- `A client can ask the service to attach it to a Session, to resize the Session's pseudo terminal, and to wake a stopped Session from its journal` (from 18)
- The interactive shell's slash command table and its panels (existing).
- `background Sessions pass -w through to Session startup and wait for attached approval` (from 40)
Produces (exact, because later tickets and the ledger build on it):
- `/background and /bg hand the Session to the service`

## Acceptance criteria

- [ ] AC1 After one Turn issue /background with no prompt. Compare screen and Client exit after the service takes ownership. Keep the same idle Session and journal without another request. Verify: AS2 conhost against `slash-background-120x40.json`. In Ryuzi also inspect agents --json at AS4.
- [ ] AC2 Run /bg with a follow-up prompt. Deliver it after handoff with the original history and append the reply to the same journal. Verify: AS2 against `slash-background-120x40.json` and AS4 compare prompt, history facts and journal identity.
- [ ] AC3 Given `/background` run in a Session that is already a background Session (attached), then the result is what the recording shows (a message, or the client leaving), and no second Session exists. Verify: an AS2 test against the recording.
- [ ] AC4 Inject a failed launcher. Keep the Session and writer in the terminal. Show one plain error row explaining that the service could not start in Ryuzi’s own words. Never claim backgrounded. Verify: local AS2 fault test and journal lock. The harness cannot force this failure. Mark it not measured.
- [ ] AC5 Run /stop while attached. Match screen and exit, end the worker tree and retain the journal and any owned worktree. Verify: AS2 conhost against `slash-stop-120x40.json`. In Ryuzi compare the active list and stopped entry under --all at AS4. Use the existing worktree example `bg-worktree-permission.json` expected.stopWaiting for retention.
- [ ] AC6 Given the interactive shell that is not a background Session, when `/stop` runs, then the screen shows what the recording shows (an error row or the command's absence), and nothing is stopped. Verify: an AS2 test against the recording.
- [ ] AC7 Given the service runs with one Session, when `/daemon` runs, then the screen shows the panel of the new recording tests/fixtures/background/slash-daemon-120x40.json: the service's state and the Sessions it owns, with the rows and keys the recording shows. Verify: an AS2 test against the recording.
- [ ] AC8 Given no service runs, then `/daemon` shows the panel the recording shows for that case. Verify: an AS2 test against the recording.
- [ ] AC9 Given the panel, when its actions that need no change outside the temporary profile are used (the ones the recording could run), then the service's state changes as the recording shows. Verify: an AS2 test and an AS4 read of the profile.
- [ ] AC10 Update R49 and R50 with 20 and retain gaps for missing F02 actions or F03 alias discovery. Keep R51 partial for installation and inaccessible actions. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job.

For AC1 to AC3 and AC5 to AC9 use an AS2 test on conhost (ADR 0001), which compares the screen, with an AS4 read of the profile where the criterion names one. The test sets `RYUZI_CONFIG_DIR` to a temporary folder and ends only the processes it recorded by id. By ADR 0025 the prose the Provider receives is not compared here.

Guards, true today and kept: the three names appear in the slash command list.

## Edge cases to pin

- `/background` typed while a Turn runs: what the recording shows (queued, refused, or moved after the Turn).
- `/bg` and `/background` behave the same.

## Scope

Owns: background-slash, and the state and proof of the ledger rows of R49, R50 and R51.
Touches shared: the shell's slash command table (three entries, which exist as names).
Out of scope: cloud routines (F14). `/daemon`'s actions that install the service persistently or change the machine (the `ask` value of `daemonColdStart`, an installed service): they are not run in the recording and the ledger row of R51 names them as a gap.

## Hints (may be stale)

- Use a separate terminal case per slash command, including a held Turn for the busy case. Use terminal launches with args and steps. Start the foreground Session with a known --session-id. After handoff use attach and stop with its known prefix in later terminal launches. Finish every case by stopping its Sessions and checking service exit. Inspect JSON separately in Ryuzi tests.
- Source: `chunk-2r1tn8qs.js` (`/background`: `argumentHint` `[prompt]`, immediate when the argument is empty), `chunk-t1ea5qt1.js` (`/stop`), `chunk-dq0qkezy.js` (`/daemon`: "Manage background services and routines", needs the terminal UI).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
