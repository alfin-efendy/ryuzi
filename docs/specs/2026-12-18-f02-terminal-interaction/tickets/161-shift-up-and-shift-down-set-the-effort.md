---
id: f02-terminal-interaction/161
type: story
title: "Shift+Up and Shift+Down raise and lower the effort"
status: ready-for-agent
blocked_by: []
covers: [R57]
areas: [keys/effort]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 161: Shift+Up and Shift+Down raise and lower the effort

## Outcome

Shift+Up raises the effort of the Session by one level and Shift+Down lowers it, and the notice above the composer names the level. Demo path: on a Model with effort levels press Shift+Up, send a prompt and read the effort in the request.

## Why

The changelog of 2.1.354 says "Added Shift+Up/Down (Apple Terminal: Ctrl+X then = or -) to set effort". Ryuzi has the keys of 2.1.337 in its table (`chat:increaseEffort`, `chat:decreaseEffort`) without an effect. The reference offers them on clouds for the newest Models only, and neither behind its vendor's gateway nor on its vendor's API with telemetry off. Ryuzi offers them for every Provider whose Model has effort levels (product-parity/D1). Spec: f02-terminal-interaction R57.

Static reading, which the recording confirms or corrects (chunk-7efwbsvy.js): a step beyond the top of the keys' range shows `shift+↑ stops below max · /effort max to set it`, and a change that would lose a warm prompt cache asks first, over the draft.

## Interfaces

Consumes (exists at this ticket's base):
- `/effort` with its levels for each Model and the Session's effort, and the notice row (R77, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when Shift+Up and Shift+Down are pressed on an empty draft, on a draft with text, with the command menu open, with a selection, while a Turn runs, at both ends of the range, five times within a second, and after a Turn with a warm cache, when Ctrl+X and `=` or `-` are pressed, and on a Model without effort levels, then the notices, the question, the settings files and the effort of the next request are recorded. The reference has no such keys on its own API with telemetry off, and the harness turns telemetry off, so each case empties `DISABLE_TELEMETRY` and `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` in its `env`; the harness's proxy still lets nothing leave the machine. If the keys do nothing even then, the fixture says so, and the static reading of Why is what AC2 compares. Verify: the new fixture tests/fixtures/terminal/effort-keys-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each case, then the level, the notice, its time and the next request equal the recording, with the Model's own levels. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a selection, then Shift with an arrow extends it and the effort stays. Verify: the existing selection tests pass, and one case of the fixture.
- [ ] AC4 Given an OpenAI Model with effort levels, then the keys change the effort of its request. Given a Model without levels, then the recorded answer shows and nothing changes. Verify: a test for each.
- [ ] AC5 Given the change is kept for the Session only or saved, then the settings file says what the recording shows. Verify: the test reads the file.
- [ ] AC6 The ledger row of R57 cites the fixture and tests and loses the effort keys from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: keys/effort.
Touches shared: the Session's effort of F04.
Out of scope: the panel of `/effort` (f04-provider-access-and-models/20) and the slider's keys.

## Open questions

None.
