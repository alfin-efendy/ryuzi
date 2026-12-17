---
id: docs-restructure-parity-audit/44
type: task
title: "Delete .scratch after the owner's yes to its preview"
status: ready-for-agent
blocked_by: [43]
covers: [R24]
areas: [scratch-removal]
size: XS
risk: high
human_gate: apply
runs: main-checkout
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: Delete .scratch after the owner's yes to its preview

## Outcome

`.scratch/` is gone from the owner's checkout, after the owner saw what it held and said yes. Demo path: `Test-Path .scratch` answers False.

## Why

The old archive is replaced by the new documents. Spec: docs-restructure-parity-audit R24, Rollout phase 7.

## Interfaces

Consumes (exists at this ticket's base):
- `migration\scratch-files.md` (from 02)
Produces: nothing.

## Acceptance criteria

- [ ] AC1 The owner saw a preview that lists the folders of `.scratch/` and its total size, and says whether its files still match `migration\scratch-files.md` by SHA-256, listing each difference. The owner said yes to that preview. Verify: the preview and the yes, recorded in the run's notes.
- [ ] AC2 `.scratch/` no longer exists, and nothing else in the main checkout changed. Verify: `Test-Path .scratch` and `git status`.

## Test seam

No test: a deletion of an untracked folder, verified by AC2.

## Scope

Owns: scratch-removal.
Touches shared: none.
Out of scope: `.agent-work/`, which stays.

## Open questions

None.
