---
id: f13-host-handoff/10
type: story
title: "A Session remembers where the clone of its GitHub repository is"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [deep-link/repo-paths]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: A Session remembers where the clone of its GitHub repository is

## Outcome

A deep link that names a repository opens in the user's clone of it, because each interactive Session in a GitHub repository writes down its folder. Demo path: start Ryuzi once in a clone whose `origin` is `https://github.com/Owner/Name.git`, then read `githubRepoPaths` in `~/.ryuzi.json`.

## Why

Ticket 06 reads `githubRepoPaths`, and nothing writes it, so every link with `repo=` would open the home folder. The reference writes it at the start of an interactive Session (chunk-pg6h4z18.js, `LMl`: "Not in a GitHub repository, skipping path mapping update"), and the changelog up to 2.1.358 does not touch it. Spec: f13-host-handoff R19.

## Interfaces

Consumes (exists at this ticket's base):
- Ryuzi's global state file and its writer (existing, `crates/ryuzi-engine/src/adapters/output/profile.rs`, ADR 0004).
- The repository root of the working folder (existing).

Produces (exact, because 06 reads it):
- `githubRepoPaths` in Ryuzi's global state file: an object whose keys are `owner/name` in lower case and whose values are lists of folders, the newest first.

## Acceptance criteria

- [ ] AC1 The reference's state file is recorded as tests/fixtures/cli/github-repo-paths.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, after the start of an interactive Session in: a clone whose `origin` is an `https://github.com/` address, and one with a `git@github.com:` address; a subfolder of it; a second clone of the same repository; a clone whose `origin` is another host; a folder that is no repository; and after a print run in a clone. Git runs with the variables of product-parity/D38. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each of those starts, then `githubRepoPaths` equals the recording: the key in lower case, the real path of the repository's root, and the folder moved to the front when it is listed already. Verify: a test at AS2 that reads Ryuzi's state file after each start.
- [ ] AC3 Given a repository on another host, a folder that is no repository, or a print run, then the file changes only as recorded. Verify: a test at AS1 and AS2 reads the file.
- [ ] AC4 Given a failure to read the remote or to write the file, then the Session starts as usual and only the debug log names the reason. Verify: a test at AS2 with a `git` stub that fails.
- [ ] AC5 The other members of the state file stay as they are. Verify: the test of AC2 compares the rest of the file.
- [ ] AC6 The ledger row of R19 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal program at AS2 of the root spec on conhost with an isolated profile, observed through the state file.

## Scope

Owns: deep-link/repo-paths.
Touches shared: the global state file (one key) and the start of the interactive Session.
Out of scope: reading the key for a link (06), and removing a folder that no longer holds the clone, which the reference does in a folder picker of another feature (chunk-26kr4023.js).

## Open questions

None.
