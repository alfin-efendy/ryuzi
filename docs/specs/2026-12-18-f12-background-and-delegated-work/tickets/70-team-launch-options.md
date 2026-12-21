---
id: f12-background-and-delegated-work/70
type: story
title: "Select teammate mode and parse a teammate launch"
status: ready-for-agent
blocked_by: [27]
covers: [R62, R63]
areas: [team-launch-options]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 70: Select teammate mode and parse a teammate launch

## Outcome

Demo path: Select a local teammate backend and inspect a separate invocation with no lead.

## Why

The backend choice and teammate identity are independent of shutdown. Spec: f12-background-and-delegated-work R62, R63.

## Interfaces

Consumes (exists at this ticket's base):
- `a Session team roster with running and idle members, inbox delivery and cancellation through the engine launcher` (from 27)
- Hidden CLI options (existing).
Produces (exact, because later tickets and the ledger build on it):
- Teammate launch mode and identity in the Session

## Acceptance criteria

- [ ] AC1 Record `teammate-mode-print.json` with auto, tmux, iterm2, in-process and an invalid value in the setting and then the option. Conflict the two valid sources and compare selection or refusal on Windows without pane hosts. Verify: AS1 parser and AS3 first request or failure against the recording and `chunk-ht86dyvc.js` --teammate-mode choices. Keep TMUX_PANE unchanged under ADR 0004. Use a named Agent call only with a local in-process backend.
- [ ] AC2 Start a single process without a lead in `teammate-alone-print.json`. Supply --agent-id, --agent-name, --team-name, --agent-color, --agent-type and --lead-verify-key with synthetic inputs. Compare parsing, identity and team facts if visible, requests or absence, exit and files. Verify: AS1 and AS3 compare with a plain control. Use a bounded timeout and mark a wait as a wait.
- [ ] AC3 Keep R62 partial for real pane spawn and F10 hooks. Keep R63 partial for lead handshake, F08 --plan-mode-required and any unseen identity behaviour. Cite 70. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Compare each participant’s requests, Task transitions, tool results and notification facts. Use held replies to prove overlap and causal order. Avoid a fixed order between independent requests. Use a controlled Ryuzi Provider for races the mock queue cannot target and mark these source cases not measured. Use `chunk-ht86dyvc.js` hidden teammate options and `chunk-w5hzhzjk.js` teammateMode. No live host or second comparator.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: team-launch-options.
Touches shared: CLI parsing and settings.
Out of scope: F08 plan mode and external pane creation.

## Open questions

None.
