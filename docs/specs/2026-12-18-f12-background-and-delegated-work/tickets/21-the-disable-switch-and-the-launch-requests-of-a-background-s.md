---
id: f12-background-and-delegated-work/21
type: story
title: "The disable switch and the launch requests of a background Session"
status: ready-for-agent
blocked_by: [20, 67]
covers: [R52, R55]
areas: [background-launch-requests]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The disable switch and the launch requests of a background Session

## Outcome

R52, R55 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: set `RYUZI_DISABLE_AGENT_VIEW=1` and run `--bg "Say hello."` to read the refusal. Then unset it, configure a helper Model, run `--bg "Say hello."` again, and read the title, classification and label requests and the name that `agents --json` shows.

## Why

The open work of R52, R55. Spec: f12-background-and-delegated-work R52, R55. R52 carries `Deviates: ADR 0004` (the variable is renamed). R55 carries `Deviates: ADR 0037` (no product header) and is bounded by ADR 0007 (helper requests) and by ADR 0025 and 0079 (the prose of the requests is Ryuzi's own).

## Interfaces

Consumes (exists at this ticket's base):
- The Active Model and helper Model resolver (existing).
- The `disableAgentView` key, which the settings reader lists as a known key and does not act on (existing).
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
- `the agent view dispatches a prompt through the launch request of 16` (from 67)
- `/background and /bg hand the Session to the service` (from 20)
Produces (exact, because later tickets and the ledger build on it):
- Gate and helper request proof for R52 and R55

## Acceptance criteria

- [ ] AC1 Run --bg with RYUZI_DISABLE_AGENT_VIEW=1 and separately with disableAgentView true in profile settings. Compare refusal, empty stdout, exit and absence of service and job files. Check that Ryuzi ignores the comparator variable in isolation. Verify: AS1 against `bg-launch-piped.json` negativePaths[1], the new setting case and `chunk-5kmbjrwz.js` disableAgentView. Stop the successful Ryuzi control by its returned id.
- [ ] AC2 Repeat both opt-outs for terminal agents, /background and /bg, then piped agents and agents --json. Match visibility, invocation results and absence of service startup. Verify: AS2 conhost and AS1 pipe checks against the two disabled fixtures. Compare the piped variable refusal with `agents-list-piped.json` negativePaths[0].
- [ ] AC3 With a helper Model on the Active Model’s Provider, send a streamed title request without tools before the Turn. After the reply classify its tail without streaming and retry invalid JSON once asking for the object alone. Then request a lowercase label of two to four words from prompt and reply without streaming. Use the result as the Session name. Verify: AS3 against `bg-launch-piped.json` expected.requests and expected.profile.job. Compare order, streaming, tools and prompt facts. Apply ADR 0037 to headers. Check the label in `agents-list-piped.json` expected.running.afterTurn.
- [ ] AC4 Set CLAUDE_CODE_BG_CLASSIFIER_MODEL to a second Model on the same Provider. Compare which helper requests use the override. Never route history to another Provider. Verify: AS3 compare model fields with bg-classifier-piped.json and the unset control. Replay using RYUZI_BG_CLASSIFIER_MODEL.
- [ ] AC5 With no helper Model, send only the main Turn and retain the prompt as name. With no prompt send no requests (ADR 0007). Verify: AS3 count both cases locally. Compare the fallback name with `agents-list-piped.json` expected.running.duringTurn and state with expected.running.afterTurn. The no-helper case is an ADR test, not a separate measurement.
- [ ] AC6 The ledger rows of R52 and R55 in `ledger.md` read `delivered` with the tests of AC1 to AC5 as their proof and 21 as their ticket, or `partial` with a `gap:` for missing F03 discovery, F04 Model resolution or unmeasured cases (root spec, ledger states and D37). `make docs-index` was run and the changed `index.md` is committed. Verify: read the two rows, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Record AC1 and AC2 refusals in bg-disabled-piped.json and bg-disabled-120x40.json, separately. Use a known foreground id for the slash case and stop it if transferred. For AC4 use bg-classifier-piped.json. Seed a completed print conversation with -p --session-id <known UUID>. Use --bg --resume with that full id, then stop by its first eight characters (bg-resume.json expected.idle). Never use --bg --session-id to choose a short id (bg-launch-piped.json negativePaths[3]). Finish each case with stop for each surviving Session and check service exit. Never interpolate a random short id or mix terminal and print launches. Supply a follow-up prompt on resume. Wait through classification using sequential list launches. Non-target Models get the mock’s fixed answer. Compare only Model selection here. Keep AC3 on the original cold-launch fixture.

The family spec's Testing decisions, by the seam of each criterion: AS1 for the refusals on a pipe, AS2 on conhost for the screens, and AS3 at the recording Provider endpoint for the requests, with the service running in a temporary profile and repository.

## Edge cases to pin

- A launch that the switch refuses leaves the profile as it was: no `daemon.lock` and no `jobs/` entry.

## Scope

Owns: background-launch-requests, and the state and proof of the ledger rows of R52, R55.
Touches shared: the settings reader (one key acted on), the `--bg` launch path of 16 (one gate before it starts the service), the agent view of 67 and `/background` of 20 (one gate each).
Out of scope: the service itself (16), and the agent view and `/background` themselves (67, 20).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-launch-piped.json`.
- The comparator's gate text is in chunk-5kmbjrwz.js (`is disabled by CLAUDE_CODE_DISABLE_AGENT_VIEW` and `is disabled by the 'disableAgentView' setting`). Its classification and label requests are in chunk-tg43g3rb.js.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
