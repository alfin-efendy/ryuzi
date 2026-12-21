---
id: f12-background-and-delegated-work/68
type: story
title: "Apply agent view options to dispatched Sessions"
status: ready-for-agent
blocked_by: [05, 67]
covers: [R42]
areas: [background-dispatch-options]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 68: Apply agent view options to dispatched Sessions

## Outcome

Demo path: Choose a Model and agent in agents and inspect the dispatched Turn.

## Why

The option belongs to the new Session even when the view remains open. Spec: f12-background-and-delegated-work R42.

## Interfaces

Consumes (exists at this ticket's base):
- `the agent view dispatches a prompt through the launch request of 16` (from 67)
- `Session agent definitions with prompt and narrowed tools` (from 05)
Produces (exact, because later tickets and the ledger build on it):
- Effective launch options for the dispatched Session

## Acceptance criteria

- [ ] AC1 Record one terminal dispatch per --model, --effort, --agent, --settings and --setting-sources plus an unset control. Use a seeded definition with an identifiable instruction and tool restriction. Verify: AS3 and AS4 compare Model, effort, agent facts and effective settings against `agent-view-options-120x40.json`.
- [ ] AC2 Repeat for --add-dir, --restricted, --mcp-config with and without --strict-mcp-config, and each permission option including --inherit-permission-mode. Check the accessible test directory, local stdio peer list, mode and available mode changes. Compare --permission-mode default, --dangerously-skip-permissions and --allow-dangerously-skip-permissions separately. Verify: AS2 footer and AS4 effects in Ryuzi. Use the recorded requests and job files for observable cases. For hidden state compare `chunk-sk23fbq3.js` agents options and `chunk-6cmfpxzf.js` dispatchDefaults and dispatchExtraArgs. Mark source-only cases not measured. Check CLI precedence over inherited mode in `chunk-6cmfpxzf.js` permissionModeInherited. Keep auto unavailable (ADR 0025).
- [ ] AC3 Retain R42 gaps for F10 plugin contributions, F09 managed settings, F02 actions and any unobserved behaviour. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Use one disposable profile per terminal case with no other Sessions, no worktrees and a single dispatch. For a generated id, select only that new row in the view and stop it through confirmed removal (remove-dirty-sibling-120x40.json steps selected-drop, remove-choice and after-remove). Verify the job is gone and the service exits. Never feed generated ids to later launches. If the view cannot provide this cleanup, use the cited source path and mark it not measured. Pass a local executable via --mcp-config. Do not contact a remote server.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-dispatch-options.
Touches shared: view argument forwarding.
Out of scope: implementing plugins, managed settings or mode cycling.

## Open questions

None.
