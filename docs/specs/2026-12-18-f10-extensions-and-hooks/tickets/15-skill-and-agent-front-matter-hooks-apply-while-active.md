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
- Agent files that register as agent types in print mode (existing, ADR 0066).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness (see Hints), when a skill and an agent file each declare `hooks` in their front matter, in the shape of a settings file's `hooks`, then the fixture records for each when its hooks start and stop applying, which events they run for, and what the hook log shows before, during and after, as a fixture beside the existing ones in `tests/fixtures/extensions/`. A case whose hook command starts a shell runs outside the command sandbox, as the harness rules say. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a skill with a `hooks` key, then its hooks do not run before the skill is invoked, run from the point the recording shows them start applying, and do not run after the point it shows them stop. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given an agent file with a `hooks` key, then the same holds while the agent runs, as the recording shows. Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given a project skill with a `hooks` key in a workspace that was never trusted, when a print run invokes it, then its hooks do not run, because print mode runs nothing that an untrusted workspace's own files declare (ADR 0052). Verify: a test at AS1 with a workspace that is not trusted.
- [ ] AC5 The ledger row of R30 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS5 of the root spec: print runs with a versioned skill folder in a temporary profile.

## Scope

Owns: hooks/front-matter.
Touches shared: none.
Out of scope: What an agent type does once it runs (F12). The other front matter keys of a skill (`21`) and the loading of agent files in the shell and from plugins (`43`).

## Hints (may be stale)

The reference's schema names the key for a skill ("Hooks registered while this skill is active. Same shape as settings.json `hooks`.") and for an agent file ("Hooks registered while this agent runs."): `chunk-pahkf1dq.js` of the reference modules. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`.

## Open questions

None.
