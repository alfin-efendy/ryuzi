---
id: f09-settings-and-policy/25
type: story
title: "The trust state lock waits as the lock-wait variable allows"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [trust/lock-wait]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: The trust state lock waits as the lock-wait variable allows

## Outcome

A write to the state file waits for the lock beside it as the reference waits, and the lock-wait variable lengthens that wait where the reference lets it. Demo path: hold the lock, grant trust, and compare the wait and the file with the recording. Then hold the lock during a write that the variable governs, set the variable to several values, and compare again.

## Why

Ryuzi reads no lock-wait variable, and nothing records the reference's wait. The reference's source shows that the variable lengthens the wait only for the writes that are marked lock-only (chunk-48dbct1s.js: "lockOnlyCaller" with "CLAUDE_CODE_CONFIG_LOCK_WAIT_MS"). Every other write retries on a fixed schedule of 200, 400, 800, 1600, 3200 and 4000 ms, each multiplied by a random factor from 1 up to 2 (chunk-48dbct1s.js: "GXd=[200,400,800,1600,3200,4000]"). The trust grant is not lock-only there. The writers that are lock-only are `mcp add` and `mcp remove` in the user and local scopes and the saving of declined plugins (chunk-apeq4vjx.js: "writesOnlyUnderLock"). So the recording decides which of Ryuzi's writes the variable reaches. Spec: f09-settings-and-policy R35.

## Interfaces

Consumes (exists at this ticket's base):
- The lock beside the global state file, which every write of that file takes, and its stale age `LOCK_STALE` of 10 s (existing).
- The variable name `RYUZI_CONFIG_LOCK_WAIT_MS`, which ADR 0004's rule gives `CLAUDE_CODE_CONFIG_LOCK_WAIT_MS` (existing: the rule).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's wait for the lock, taken through the stock harness (print mode and a terminal, against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home). The cases hold the lock for a time shorter than the first retry, within the retry schedule, and longer than the whole schedule, and each is run with the variable unset and set to 0, to a value below the hold and to a value above it. They cover the trust grant and a lock-only write (`mcp add` in the user scope). Each case records the time from the start of the write to the entry in the state file, and the final content of the state file. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a held lock, when trust is granted, then the time until the entry is in the state file lies inside the interval that the recording gives for the same hold (the reference's retry delays carry a random factor, so the recording gives an interval and not one value), with the variable unset and with it set, and the final state file equals the recording. Verify: a test at the file seam compares the fixture.
- [ ] AC3 Given a held lock and `RYUZI_CONFIG_LOCK_WAIT_MS` set to each recorded value, when `mcp add` in the user scope writes, then the wait and the final state file equal the recording for that value. Verify: a test at the file seam compares the fixture.
- [ ] AC4 The ledger row of R35 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS4 of the root spec: a temporary profile and workspace, observed through the files written.

## Edge cases to pin

- A lock that nobody refreshes: how long the reference honours it before it takes the lock over, against Ryuzi's `LOCK_STALE` of 10 s.
- A value of the variable that is not a number.

## Scope

Owns: trust/lock-wait.
Touches shared: the lock of the global state file (one function).
Out of scope: The concurrent grant itself, which is delivered. The options of `mcp add` (F11).

## Hints (may be stale)

The reference's lock is the path of the state file with `.lock` added, taken by a lock library that creates it as a folder (chunk-48dbct1s.js, `lockfilePath`). A recording case can create that folder in its `prepare` step and remove it after the hold time with a timer. Ryuzi's lock is a file of the same name (`LOCK_STALE` in `crates/ryuzi-engine/src/adapters/output/profile.rs`).

## Open questions

None.
