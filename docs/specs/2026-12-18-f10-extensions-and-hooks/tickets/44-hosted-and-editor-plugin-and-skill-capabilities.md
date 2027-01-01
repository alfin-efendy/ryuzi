---
id: f10-extensions-and-hooks/44
type: story
title: "Hosted and editor plugin and skill capabilities"
status: draft
blocked_by: []
covers: [R31, R44, R70, R71]
areas: [hosts/plugins-and-skills]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: Hosted and editor plugin and skill capabilities

## Outcome

The hidden `edit-hook` and `edit-skill-overrides` subcommands apply one edit read as JSON for an editor host, the web account's plugin and skill sync and the plugins and hooks forwarded to cloud sessions work, and the plugin and skill settings that a desktop or cowork host passes in are read. Demo path: none until the hosts spec of the server and web-app phase exists.

## Why

All four rows are deferred to the server and web-app phase (product-parity/D17, D19, ADR 0076). Spec: f10-extensions-and-hooks R31, R44, R70, R71.

## Interfaces

Consumes (exists at this ticket's base):
- Nothing: the hosts spec of the server and web-app phase does not exist yet.

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given Ryuzi's own hosts, when an editor, a hosted service or a desktop host passes a hook edit, a skill state edit, a synced plugin or skill or a plugin setting, then Ryuzi applies it as the reference does. Verify: waits for the hosts spec of the server and web-app phase, which restates this criterion.

## Test seam

No test: a placeholder that holds the deferred rows until the hosts spec exists.

## Scope

Owns: hosts/plugins-and-skills.
Touches shared: none.
Out of scope: everything before the server and web-app phase. The web account's sync switches (`syncClaudeAiPlugins`, `syncClaudeAiSkills`) are F14's (spec D12).
Kept here for the further platforms phase (product-parity/D16): on macOS a `git-subdir` plugin of a private repository installs also when Apple's git keeps the HTTPS login in the keychain (2.1.348).

## Open questions

- The hosts spec of the server and web-app phase does not exist yet. This story is rewritten, and its criteria restated, when that spec is approved.
