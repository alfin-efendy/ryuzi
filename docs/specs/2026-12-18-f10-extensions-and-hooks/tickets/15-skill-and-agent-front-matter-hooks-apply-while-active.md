---
id: f10-extensions-and-hooks/15
type: story
title: "Skill and agent front matter hooks apply while active"
status: ready-for-agent
blocked_by: []
covers: [R30]
areas: [hooks/front-matter]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Skill and agent front matter hooks apply while active

## Outcome

A skill's or an agent file's `hooks` front matter registers hooks that apply only while the skill or agent is active. Demo path: invoke a skill whose front matter declares a PreToolUse hook and read the hook log, then end the skill and read it again.

## Why

Nothing records hooks in front matter and Ryuzi ignores the `hooks` key. Spec: f10-extensions-and-hooks R30.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the `hooks` key of a skill and of an agent file is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with a `hooks` key, when it is active, then its hooks run, and when it is not, they do not. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given an agent file with a `hooks` key, then the same holds while the agent runs. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R30 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS5 of the root spec: print runs with a versioned skill folder in a temporary profile.

## Scope

Owns: hooks/front-matter.
Touches shared: none.
Out of scope: What an agent type does once it runs (F12).

## Open questions

None.
