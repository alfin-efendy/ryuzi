---
id: f03-command-and-mention-discovery/05
type: story
title: "User and project commands match their recordings, clashes and front matter included"
status: ready-for-agent
blocked_by: []
covers: [R12, R13, R14]
areas: [discovery/contributed-commands]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: User and project commands match their recordings, clashes and front matter included

## Outcome

User and project commands and skills are listed, chosen and run as recorded, name clashes resolve as recorded, and the front matter of a command is read as recorded. Demo path: put commands in the user and project folders and compare the menu with `tests/fixtures/discovery/contributed-commands-120x40.json`.

## Why

Rows R12, R13 and R14 are partial: the skills menu rows, the typed and run commands, the clashes and the YAML description cases are not compared or not measured. Spec: f03-command-and-mention-discovery R12, R13, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/skills-120x40.json`, when replayed, then the menu rows equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/discovery/contributed-commands-120x40.json` and its 80x24 sibling, when their typed and run commands are replayed, then the cells equal the recordings. Verify: a test at the terminal seam compares both fixtures.
- [ ] AC3 The reference's resolution of a project command that clashes with a built-in command, a bundled skill or a user skill is recorded as a fixture, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given the recordings of those clashes, when Ryuzi lists and runs the names, then the entries and the command that runs equal them, a user command replacing a bundled skill excepted (waits for F10). Verify: a test at the terminal seam compares the fixture.
- [ ] AC5 Given `tests/fixtures/discovery/descriptions-yaml-120x40.json`, when replayed, then empty, duplicate, commented and folded descriptions equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC6 The ledger rows of R12, R13 and R14 name the new tests as proof, and their gaps say only what waits for F10. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/contributed-commands.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: loading skills and plugins and what a contributed command sends (F10).

## Hints (may be stale)

The front matter parser is `crates/ryuzi-engine/src/adapters/output/front_matter.rs`; the loader is `crates/ryuzi-engine/src/adapters/output/commands.rs`.

## Open questions

None.
