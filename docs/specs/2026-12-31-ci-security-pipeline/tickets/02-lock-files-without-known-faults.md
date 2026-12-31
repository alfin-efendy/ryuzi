---
id: ci-security-pipeline/02
type: task
title: "The lock files hold no vulnerable or yanked version"
status: done
blocked_by: []
covers: [R19]
areas: [dependencies/lock-files]
size: XS
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 02: The lock files hold no vulnerable or yanked version

## Outcome

The seven lock files hold no version with a published vulnerability and no yanked version. Ryuzi and the tools behave as before.

## Why

The dependency check of 09 can only turn green on a tree without these faults. Spec: ci-security-pipeline R19, Current state.

## Interfaces

Consumes (exists at this ticket's base):
- The requirements in the manifests, which already allow the newer versions (existing).
Produces (exact, because 09 builds on it):
- `cargo deny check advisories` exits 0 for the root and for each of the six packages under `tools/`, with yanked versions denied

## Acceptance criteria

- [ ] AC1 The lock files of the root, `tools/conpty-capture` and `tools/mcp-peer` hold `serde_json` 1.0.157 or later. Verify: a search for `serde_json` in the seven lock files, before and after.
- [ ] AC2 The lock files of `tools/conpty-capture` and `tools/mcp-peer` hold a `serde_core` that is not yanked. Verify: cargo-deny 0.22.3 prints no `yanked` notice for either package, before and after.
- [ ] AC3 cargo-deny 0.22.3 reports no vulnerability and no yanked version for any of the seven manifests. Verify: its output for each manifest, before and after.

## Test seam

No new test: only lock files change. The full default lane and the tests of the five tool packages guard the behaviour.

## Edge cases to pin

- An advisory published after 2026-12-31 for another crate counts too. Update that crate as well when a fixed version fits the present requirement, and name it in the pull request.
- A `Cargo.toml` changes only when its requirement forbids every fixed version.

## Scope

Owns: dependencies/lock-files.
Touches shared: the seven lock files.
Out of scope: `deny.toml` (09), the unmaintained `paste` and the unsound `lru` 0.12.5, which only warn, and every other update.

## Hints (may be stale)

`cargo update -p serde_json` and `cargo update -p serde_core`, with `--manifest-path` for a tool. A cargo-deny configuration of three lines is enough for the check: `[advisories]` with `yanked = "deny"`.

## Open questions

None.
