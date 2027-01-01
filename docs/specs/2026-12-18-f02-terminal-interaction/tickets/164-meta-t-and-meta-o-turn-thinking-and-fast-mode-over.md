---
id: f02-terminal-interaction/164
type: story
title: "Meta+T turns thinking over and Meta+O turns fast mode over"
status: draft
blocked_by: []
covers: [R57]
areas: [keys/thinking-and-fast]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 164: Meta+T turns thinking over and Meta+O turns fast mode over

## Outcome

Alt+T switches thinking on or off for the Session and Alt+O does the same for fast mode, each with its notice. Demo path: press Alt+O on an Anthropic Model, send a prompt and read the `speed` member of the request.

## Why

`chat:thinkingToggle` and `chat:fastMode` are bound in Ryuzi's key table and do nothing. The switches themselves are not built yet. Spec: f02-terminal-interaction R57.

## Interfaces

Consumes (exists at this ticket's base):
- Thinking on or off for the Session, which f04-provider-access-and-models/22 builds, and fast mode for the Session, which f04-provider-access-and-models/23 builds.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when Meta+T and Meta+O are pressed on an empty draft, on a draft with text, while a Turn runs and twice within a second, on a Model that takes the switch and on one that does not, then the notices, any question, the settings files and the next request are recorded. Verify: the new fixture tests/fixtures/terminal/thinking-and-fast-keys-120x40.json exists, names the reference build, and `make docs-check` accepts it. Fast mode asks the vendor's service for leave, so its cases set `CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK`.
- [ ] AC2 Given each case, then the notice, the setting and the next request equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a Model or Provider without thinking or fast mode, then the recorded answer shows and nothing changes. Verify: the same test and one on an OpenAI Model.
- [ ] AC4 The ledger row of R57 cites the fixture and tests and loses the two keys from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: keys/thinking-and-fast.
Touches shared: the switches of F04.
Out of scope: `/fast` and the thinking settings (F04).

## Open questions

- Waits for f04-provider-access-and-models/22 and f04-provider-access-and-models/23. The ticket set cannot hold an edge to another spec. This ticket becomes `ready-for-agent` once both are done. Nothing else is open.
