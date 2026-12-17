---
id: f10-extensions-and-hooks/25
type: story
title: "Bundled skills and managed skills load or are turned off"
status: ready-for-agent
blocked_by: []
covers: [R42, R43]
areas: [skills/bundled-and-managed]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: Bundled skills and managed skills load or are turned off

## Outcome

The bundled skills are offered unless `disableBundledSkills` or `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS` turns them off, two variables turn off the two named bundled skills, and skills from managed settings load unless `CLAUDE_CODE_DISABLE_POLICY_SKILLS` is set. Demo path: print a turn and read the Skill tool's listing.

## Why

Ryuzi ships no bundled skill and loads none from managed settings or a tool server. Spec: f10-extensions-and-hooks R42, R43.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the bundled skills and the skills of managed settings and tool servers is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given no switch, then the bundled skills appear in the listing as recorded. Verify: a test at AS1 compares the request.
- [ ] AC3 Given `disableBundledSkills`, `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS` and the two named variables, then each turns off what it names. Verify: a test per switch.
- [ ] AC4 Given a skill in managed settings and one from a tool server, then both load, and `CLAUDE_CODE_DISABLE_POLICY_SKILLS` stops the managed one. Verify: a test at AS1.
- [ ] AC5 The ledger rows of R42, R43 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests.

## Scope

Owns: skills/bundled-and-managed.
Touches shared: none.
Out of scope: The tool servers themselves (F11) and the vendor's catalog tools (F14).

## Open questions

None.
