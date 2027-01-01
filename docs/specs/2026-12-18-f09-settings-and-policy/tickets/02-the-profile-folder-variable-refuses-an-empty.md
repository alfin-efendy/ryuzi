---
id: f09-settings-and-policy/02
type: story
title: "The profile folder variable takes an empty value and a tilde as recorded"
status: ready-for-agent
blocked_by: []
covers: [R2]
areas: [settings/profile]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The profile folder variable takes an empty value and a tilde as recorded

## Outcome

An empty `RYUZI_CONFIG_DIR` is handled as the recording of the reference's empty `CLAUDE_CONFIG_DIR` shows, and a set value names the profile folder. A value that starts with `~` is not expanded, and the start says so. Demo path: start a print run with the variable empty and with it set, and compare stdout, stderr, the exit status and the files left with the recording.

## Why

Nothing records the reference's handling of an empty profile variable, and no test compares Ryuzi's handling of it. Spec: f09-settings-and-policy R2.

By reading the reference, an empty value is probably not refused in a print run. The reference reads `process.env.CLAUDE_CONFIG_DIR||<default folder>` (chunk-aksvazzk.js: ".claude${wH()}.json", chunk-gw03y702.js), so an empty value falls back to the default folders. The text `CLAUDE_CONFIG_DIR is set but empty. Unset it or set it to a folder you can write to` is part of the message of a failed login save (chunk-008htpm2.js: "Couldn't save your login"). Ryuzi has its own Provider login (ADR 0014), which has no such message. AC1 decides what is built.

2.1.352 added a warning at the start when `CLAUDE_CONFIG_DIR` starts with `~`: "it isn't expanded, so each project gets its own config folder". The strings of 2.1.358 hold "CLAUDE_CONFIG_DIR needs a full path. With ~, each project gets its own config folder". Ryuzi gives no warning.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's handling of an empty `CLAUDE_CONFIG_DIR` and of a set one, through the stock harness: print mode against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home. The harness's own `CLAUDE_CONFIG_DIR` is replaced through the case's `env`. Each run records stdout, stderr, the exit status, the model of the request and every file left in the profile folder, the home folder and the workspace. The set case puts a user settings file with `model` and a state file with the workspace's trust entry in the named folder. Two more cases set the variable to `~/probe` and to `~`, in print mode and in the shell. Verify: manual: the fixtures exist in `tests/fixtures/settings/` in the shape of the neighbouring fixtures, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an empty `RYUZI_CONFIG_DIR`, when a print run starts, then stdout, stderr, the exit status, the request's model and the files left equal the recording of AC1, with Ryuzi's names (`.ryuzi` under the home folder, `.ryuzi.json` beside it). Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `RYUZI_CONFIG_DIR` set to a folder that holds `settings.json` with a `model` and `.ryuzi.json` with the workspace's trust entry, when a print run starts, then the request carries that model, the workspace counts as trusted, and nothing is read from `.ryuzi` under the home folder. Verify: a test at the print seam observes the request and the files left.
- [ ] AC4 Given `RYUZI_CONFIG_DIR` that starts with `~`, then it is taken as a path under the working folder, as recorded, and the warning stands where the recording has it, with the variable's Ryuzi name. Verify: a test at the print seam and one at the shell seam compare the fixture.
- [ ] AC5 The ledger row of R2 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk. The shell at AS2 for the warning of AC4.

## Scope

Owns: settings/profile.
Touches shared: none.
Out of scope: The `--settings` source (03).

## Hints (may be stale)

Ryuzi already treats an empty value as unset: `config_dir` in `crates/ryuzi-engine/src/adapters/output/profile.rs` filters it out. If the recording agrees, the ticket adds the recording and the tests only.

## Open questions

None.
