---
id: f12-background-and-delegated-work/21
type: story
title: "The disable switch and the launch requests of a background Session"
status: ready-for-agent
blocked_by: [16, 19, 20]
covers: [R52, R55]
areas: [background-launch-requests]
size: M
risk: low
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
- The code, tests and fixtures that the ledger rows of R52, R55 name (existing).
- The `disableAgentView` key, which the settings reader lists as a known key and does not act on (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
- `ledger rows R42, R48 of the family are delivered` (from 19)
- `ledger rows R49, R50, R51 of the family are delivered` (from 20)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R52, R55 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given `RYUZI_DISABLE_AGENT_VIEW=1`, when `--bg "Say hello."` runs on a pipe, then stdout is empty, stderr is `'--bg' is disabled by RYUZI_DISABLE_AGENT_VIEW.` and a newline, the exit status is 1, and no service starts and no job is written. Given `"disableAgentView": true` in `.ryuzi/settings.json` instead, then the refusal reads `'--bg' is disabled by the 'disableAgentView' setting.` in the same form. Given only `CLAUDE_CODE_DISABLE_AGENT_VIEW=1`, then the launch goes ahead, because Ryuzi never reads `CLAUDE_*` names (ADR 0004). Verify: an AS1 test (argv, pipes and a fresh profile, then bytes, exit status and profile effects) compares the first case with the `negativePaths` entry of `tests/fixtures/background/bg-launch-piped.json`, which records the comparator's name `CLAUDE_CODE_DISABLE_AGENT_VIEW` (only the variable name changes, by ADR 0004), and compares the setting case with a new recording of the reference that this ticket adds under `tests/fixtures/background/`.
- [ ] AC2 Given `RYUZI_DISABLE_AGENT_VIEW=1` or the `disableAgentView` setting, then the other three things the switch turns off are off: `agents` on a terminal opens no agent view, `/background` and `/bg` are not offered in the shell, and no launch starts the background service. What the comparator prints and draws in each case is recorded in the same new recording, and Ryuzi's output equals it apart from the names that ADR 0003 and ADR 0004 substitute. Verify: an AS2 test on conhost (ADR 0001) compares the screens of `agents` and of the composer after `/background`, and an AS1 test compares the piped `agents` and `agents --json` results, both against the new recording.
- [ ] AC3 Given a helper Model configured for the Active Model's Provider (ADR 0007) and `--bg "Say hello."`, then the background Session sends these requests to that Provider, in this order. First one title request (streamed, no tools) before the Turn. Then the Turn. Then, after the reply, one state-classification request on the reply's tail (not streamed, no tools), repeated once with a user message that asks for the JSON object alone when the answer is not valid JSON. Last, one label request (not streamed, no tools) that asks for a 2 to 4 word lowercase label, whose answer becomes the Session's `name` in `agents --json`. The requests carry no `x-app` header and no Session-id header named after another product (ADR 0037). The wording of the three requests is Ryuzi's own (ADR 0025, ADR 0079), so the test compares each request's kind, order, streaming and tools, and the facts it carries (the prompt in the title request, the reply's tail in the classification request, the prompt and the reply in the label request). It does not compare their sentences. Verify: an AS3 test at the recording Provider endpoint, with the service running in a temporary profile, against the `requests` list of `tests/fixtures/background/bg-launch-piped.json`.
- [ ] AC4 Given `RYUZI_BG_CLASSIFIER_MODEL` set to a Model ID of the Active Model's Provider, then the classification request names that ID as `model`, and the title and label requests keep the helper Model. The comparator's variable is `CLAUDE_CODE_BG_CLASSIFIER_MODEL` (ADR 0004). No helper request goes to another Provider (ADR 0007). Verify: an AS3 test at the recording Provider endpoint compares the `model` member of the three requests against a new recording of the reference that this ticket adds, taken with `CLAUDE_CODE_BG_CLASSIFIER_MODEL` set to a second Model ID that the mock Provider answers.
- [ ] AC5 Given no helper Model for the Active Model's Provider, when `--bg "Say hello."` runs, then the Turn is the Session's only request, and `agents --json` lists the Session with the prompt as its `name` and, after the Turn, the `state` `working`. The name is the value the recorded list shows while the Turn runs and before a label answer arrives, and the state is the value it shows after a Turn whose classification answer was not valid JSON. Given `--bg` with no prompt, then no request of any kind is sent (ADR 0007). Verify: an AS3 test counts the requests at the recording Provider endpoint for both cases, and compares `agents --json` with the `duringTurn` and `afterTurn` entries recorded in `tests/fixtures/background/agents-list-piped.json`.
- [ ] AC6 The ledger rows of R52 and R55 in `ledger.md` read `delivered` with the tests of AC1 to AC5 as their proof and `—` as their ticket, or `partial` with a `gap:` that names what no recording shows (root spec, ledger states and D37). `make docs-index` was run and the changed `index.md` is committed. Verify: read the two rows, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions, by the seam of each criterion: AS1 for the refusals on a pipe, AS2 on conhost for the screens, and AS3 at the recording Provider endpoint for the requests, with the service running in a temporary profile and repository.

## Edge cases to pin

- A launch that the switch refuses leaves the profile as it was: no `daemon.lock` and no `jobs/` entry.

## Scope

Owns: background-launch-requests, and the state and proof of the ledger rows of R52, R55.
Touches shared: the settings reader (one key acted on), the `--bg` launch path of 16 (one gate before it starts the service), the agent view of 19 and `/background` of 20 (one gate each).
Out of scope: the service itself (16), and the agent view and `/background` themselves (19, 20).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-launch-piped.json`.
- The comparator's gate text is in chunk-5kmbjrwz.js (`is disabled by CLAUDE_CODE_DISABLE_AGENT_VIEW` and `is disabled by the 'disableAgentView' setting`). Its classification and label requests are in chunk-tg43g3rb.js.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
