---
id: f12-background-and-delegated-work/67
type: story
title: "List and dispatch Sessions in the agent view"
status: ready-for-agent
blocked_by: [17]
covers: [R42]
areas: [background-agent-view]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 67: List and dispatch Sessions in the agent view

## Outcome

Demo path: Open agents, filter by Workspace and submit a new prompt.

## Why

Terminal users need the same jobs that a pipe lists. Spec: f12-background-and-delegated-work R42.

## Interfaces

Consumes (exists at this ticket's base):
- `a Client can list the service’s Sessions and stop one by short id` (from 17)
- `A launch request from a client to the service` (from 16)
Produces (exact, because later tickets and the ledger build on it):
- `the agent view dispatches a prompt through the launch request of 16`

## Acceptance criteria

- [ ] AC1 Show the Working selection and each row’s name, state and age. Compare the full list, --cwd and --all after stop, including Completed and exit. Verify: AS2 conhost replay `agents-filters-120x40.json` launches agents-all, agents-cwd and agents-stopped. Compare membership with expected.agentsJsonAll and preserve the distinct screen order. Use seeded registrations for generated labels until 21.
- [ ] AC2 Submit a unique prompt in the view. Capture the composer, new row, first request, Workspace, exit and empty view in `agent-view-dispatch-120x40.json`. Exercise Escape and Ctrl+C in separate cases. Verify: AS2 screen and AS4 Ryuzi list and journal checks. Match `chunk-6cmfpxzf.js` dispatchDefaults and `chunk-06334fgv.js` fleet launch. Inspect agents --json in the Ryuzi test only.
- [ ] AC3 Keep R42 partial for options (68), missing F02 actions and any unmeasured dispatch behaviour. No external kill during a terminal launch. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Use one disposable profile per terminal case with no other Sessions, no worktrees and a single dispatch. For a generated id, select only that new row in the view and stop it through confirmed removal (remove-dirty-sibling-120x40.json steps selected-drop, remove-choice and after-remove). Verify the job is gone and the service exits. Never feed generated ids to later launches. If the view cannot provide this cleanup, use the cited source path and mark it not measured.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-agent-view.
Touches shared: agents entry and launch request.
Out of scope: F02 keybindings, removal (23), dispatch defaults (68) and the disable switch (21).

## Open questions

None.
