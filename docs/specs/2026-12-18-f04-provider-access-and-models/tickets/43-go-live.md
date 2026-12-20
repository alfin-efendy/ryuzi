---
id: f04-provider-access-and-models/43
type: story
title: "Replay a Free-limited terminal scenario once on Go"
status: ready-for-agent
blocked_by: [39, 40]
covers: [R63]
areas: [access/go-live]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: Replay a Free-limited terminal scenario once on Go

## Outcome

Demo path: Run the same terminal scenario from the beginning on Go only after Free reports its specific limit and the owner supplies a lane key.

## Why

A Free refusal can block a whole proof batch. The exception is confined to the terminal tests. Spec: f04-provider-access-and-models R63 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The three ignored live scenarios and the Free catalog picker (existing).
- `complete Go dispatch for the five R60 APIs` (from 39)
- `safe Go authentication, entitlement and limit answers retaining HTTP status` (from 40)
- `Go catalog in source order with exact ID, selected API, limits, capabilities, family and prices` (from 33)
Produces (exact):
- `Free-first terminal proof with an optional single Go replay` as specified in R63.

## Acceptance criteria

- [ ] AC1 Start every scenario on Free in ADR 0080 order. Only a final structured HTTP 429 `FreeUsageLimitError` on an inference Turn qualifies. Stop on that Turn. Pass the normalized code and status to the test driver separately from rendered text. Report the refusal and wait. Verify: offline cases cover success, text spoof, generic 429, 403, catalog failure and timeout with zero Go calls.
- [ ] AC2 Absent or blank `RYUZI_LIVE_OPENCODE_GO_KEY` fails with the Free refusal even with a saved Go account. Only the replay child inherits the named key in memory. Restrict this handoff to the test harness. The ordinary executable ignores the variable. Verify: search both scenario copies, arguments, captures, logs, journals and files for a synthetic sentinel and assert no store lookup or tool inheritance.
- [ ] AC3 Fetch Go Models only after both conditions hold. Rank priced candidates by selected format preference, small class, summed base prices and catalog order. Require distinct IDs for the switch. Verify: change list order, include ties and missing prices, and fail explicitly on insufficient Models.
- [ ] AC4 Start one clean profile and Session with identical synthetic prompts. The three-prompt run uses A, A, B even on a second-Turn refusal. Verify: compare 120×40 screen replies and the single replay journal including qualified Models and no Free replies. Check both single-prompt cases and each possible refusal position.
- [ ] AC5 Output names every attempted Provider, Model and actual format, any missing format and both causes on Go failure. Never replay twice. Verify: capture offline reports including Go 429. Keep ordinary routing, other live tests and offline history consent checks unchanged.
- [ ] AC6 The R63 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. Offline first with a scripted loopback catalog, typed refusals and synthetic key. Separately the owner runs the ignored terminal tests at AS6 with small prompts and reports each batch. A Free success leaves live Go unverified.

## Scope

Owns: access/go-live.
Touches shared: terminal test driver and the replay child's isolated environment.
Out of scope: any product fallback or ordinary environment sign-in.

## Hints (may be stale)

`apps/cli/tests/terminal_live.rs:19–109`, `common/live.rs:9–33`, `common/shell.rs:735–765` serializes extra values. Use `inheritEnv` by name only (`tools/conpty-capture/src/main.rs:540–577`). See `crates/ryuzi-engine/src/adapters/output/catalog.rs:1446–1463`. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/model.ts:377–388`, `core/src/models-dev/snapshot.txt:1`, `core/src/session/to-session-error.ts:62–67`, `services/site/src/docs/content/console/go.mdx:202–225`.

## Open questions

None.
